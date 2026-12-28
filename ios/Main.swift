import UIKit
import WebKit
import Security
import CryptoKit
import VisionKit
import AVFoundation

@main
final class App: UIResponder, UIApplicationDelegate {
    var window: UIWindow?
    func application(_ application: UIApplication, didFinishLaunchingWithOptions options: [UIApplication.LaunchOptionsKey: Any]?) -> Bool {
        let win = UIWindow(frame: UIScreen.main.bounds)
        win.rootViewController = Controller()
        win.makeKeyAndVisible()
        window = win
        return true
    }
}

struct Device: Codable {
    let url: URL
    let pin: String
    let token: String
    static let query: [String: Any] = [kSecClass as String: kSecClassGenericPassword,
                                      kSecAttrService as String: "app.freehands.beta",
                                      kSecAttrAccount as String: "pc"]
    static func load() -> Device? {
        var params = query
        params[kSecReturnData as String] = true
        var result: CFTypeRef?
        guard SecItemCopyMatching(params as CFDictionary, &result) == errSecSuccess,
              let data = result as? Data else { return nil }
        return try? JSONDecoder().decode(Self.self, from: data)
    }
    static func erase() { SecItemDelete(query as CFDictionary) }
    func save() -> Bool {
        guard let data = try? JSONEncoder().encode(self) else { return false }
        var params = Self.query
        params[kSecValueData as String] = data
        params[kSecAttrAccessible as String] = kSecAttrAccessibleWhenUnlockedThisDeviceOnly
        Self.erase()
        return SecItemAdd(params as CFDictionary, nil) == errSecSuccess
    }
    static func pairing(_ link: String) -> Device? {
        guard let u = URL(string: link), u.scheme == "https", u.port == 47371,
              let host = u.host, let fragment = u.fragment else { return nil }
        let parts = host.split(separator: ".").compactMap { UInt8($0) }
        guard parts.count == 4, parts.map({ String($0) }).joined(separator: ".") == host,
              parts[0] == 10 || (parts[0] == 172 && (16...31).contains(parts[1])) ||
              (parts[0] == 192 && parts[1] == 168),
              fragment.count == 129, let url = URL(string: "https://"+host+":47371/api") else {return nil}
        var bytes = [UInt8](repeating: 0, count: 32)
        guard SecRandomCopyBytes(kSecRandomDefault, 32, &bytes) == errSecSuccess else { return nil }
        return Device(url: url, pin: String(fragment.prefix(64)), token: bytes.map { String(format:"%02x",$0) }.joined())
    }
}

final class PinDelegate: NSObject, URLSessionTaskDelegate {
    let pin: String
    init(pin: String) { self.pin = pin }
    func urlSession(_ session: URLSession, didReceive challenge: URLAuthenticationChallenge,
                    completionHandler: @escaping (URLSession.AuthChallengeDisposition, URLCredential?) -> Void) {
        guard challenge.protectionSpace.authenticationMethod == NSURLAuthenticationMethodServerTrust,
              let trust = challenge.protectionSpace.serverTrust,
              let certs = SecTrustCopyCertificateChain(trust) as? [SecCertificate], let leaf = certs.first,
              SHA256.hash(data: SecCertificateCopyData(leaf) as Data).map({String(format:"%02x",$0)}).joined() == pin else {
            completionHandler(.cancelAuthenticationChallenge,nil)
            return
        }
        completionHandler(.useCredential,URLCredential(trust: trust))
    }
    func urlSession(_ session: URLSession, task: URLSessionTask, willPerformHTTPRedirection response: HTTPURLResponse,
                    newRequest request: URLRequest, completionHandler: @escaping (URLRequest?) -> Void) { completionHandler(nil) }
}

final class Controller: UIViewController, WKScriptMessageHandler, WKNavigationDelegate, DataScannerViewControllerDelegate {
    var web: WKWebView!
    override func viewDidLoad() {
        super.viewDidLoad()
        let cfg = WKWebViewConfiguration()
        cfg.userContentController.add(self, name: "freehands")
        web = WKWebView(frame: view.bounds, configuration: cfg)
        web.autoresizingMask = [.flexibleWidth,.flexibleHeight]
        web.navigationDelegate = self
        view.addSubview(web)
        if let url = Bundle.main.url(forResource:"mobile",withExtension:"html",subdirectory:"Assets") {
            web.loadFileURL(url,allowingReadAccessTo:url.deletingLastPathComponent())
        }
    }
    func webView(_ webView: WKWebView, decidePolicyFor action: WKNavigationAction, decisionHandler: @escaping (WKNavigationActionPolicy) -> Void) {
        decisionHandler(action.request.url?.isFileURL == true ? .allow : .cancel)
    }
    func reply(_ id:Int,_ code:Int,_ value:String) {
        web.callAsyncJavaScript("window.nativeResult(id,code,value)",arguments:["id":id,"code":code,"value":value],in:nil,in:.page,completionHandler:nil)
    }
    func userContentController(_ controller: WKUserContentController, didReceive message: WKScriptMessage) {
        guard message.frameInfo.isMainFrame, let raw = message.body as? String,
              let obj = try? JSONSerialization.jsonObject(with:Data(raw.utf8)) as? [String:Any] else {return}
        switch obj["op"] as? String {
        case "scan":
            guard DataScannerViewController.isSupported else { reply(-1,400,"");return }
            AVCaptureDevice.requestAccess(for: .video) { granted in
                DispatchQueue.main.async {
                    guard granted, DataScannerViewController.isAvailable else {return}
                    let scanner = DataScannerViewController(recognizedDataTypes:[.barcode(symbologies:[.qr])],isHighlightingEnabled:true)
                    scanner.delegate = self
                    self.present(scanner, animated:true) {try? scanner.startScanning()}
                }
            }
        case "init": reply(-2,Device.load() == nil ? 404 : 200,"")
        case "clear": Device.erase()
        case "call":
            guard let id = obj["id"] as? Int, let body = obj["body"] as? String, let link = obj["link"] as? String else{return}
            guard let pc = link.isEmpty ? Device.load() : Device.pairing(link) else {reply(id,403,"Revisa el QR de la PC.");return}
            var request = URLRequest(url:pc.url,timeoutInterval:26)
            request.httpMethod = "POST"
            request.httpBody = Data(body.utf8)
            request.setValue("Bearer "+pc.token,forHTTPHeaderField:"Authorization")
            request.setValue("application/json",forHTTPHeaderField:"Content-Type")
            let session = URLSession(configuration:.ephemeral,delegate:PinDelegate(pin:pc.pin),delegateQueue:.main)
            session.dataTask(with:request) { data,response,_ in
                let code = (response as? HTTPURLResponse)?.statusCode ?? 0
                let text = data.flatMap { String(data:$0,encoding:.utf8) } ?? "PC sin conexión o identidad no verificada."
                DispatchQueue.main.async {
                    if !link.isEmpty && code == 200 && !pc.save(){self.reply(id,0,"No se pudo guardar el vínculo.");return}
                    self.reply(id,code,text)
                }
            }.resume()
            session.finishTasksAndInvalidate()
        default: break
        }
    }
    func dataScanner(_ scanner: DataScannerViewController,didAdd items:[RecognizedItem],allItems:[RecognizedItem]){
        for case let .barcode(barcode) in items {
            if let text = barcode.payloadStringValue, Device.pairing(text) != nil {
                scanner.stopScanning()
                scanner.dismiss(animated:true)
                reply(-1,200,text)
                return
            }
        }
    }
}
