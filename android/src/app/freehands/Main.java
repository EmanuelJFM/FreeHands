package app.freehands;

import static java.nio.charset.StandardCharsets.UTF_8;

import android.app.Activity;
import android.hardware.Camera;
import android.os.Bundle;
import android.security.keystore.*;
import android.view.*;
import android.webkit.*;
import android.widget.*;
import com.google.zxing.*;
import com.google.zxing.common.HybridBinarizer;
import com.google.zxing.qrcode.QRCodeReader;
import java.io.*;
import java.net.*;
import java.security.*;
import java.security.cert.*;
import java.util.concurrent.*;
import javax.crypto.*;
import javax.crypto.spec.GCMParameterSpec;
import javax.net.ssl.*;
import org.json.*;

public class Main extends Activity {
  WebView web;
  Camera camera;
  FrameLayout root;
  SurfaceView preview;
  final ExecutorService worker = Executors.newSingleThreadExecutor();
  static final String KEY = "fh.device";
  static final String PAGE = "file:///android_asset/mobile.html";

  protected void onCreate(Bundle bundle) {
    super.onCreate(bundle);
    root = new FrameLayout(this);
    root.setFitsSystemWindows(true);
    setContentView(root);
    web = new WebView(this);
    root.addView(web);
    web.getSettings().setJavaScriptEnabled(true);
    web.getSettings().setAllowFileAccess(false);
    web.getSettings().setAllowContentAccess(false);
    web.getSettings().setBlockNetworkLoads(true);
    web.setWebViewClient(
        new WebViewClient() {
          public boolean shouldOverrideUrlLoading(WebView v, WebResourceRequest r) {
            return true;
          }
        });
    web.addJavascriptInterface(this, "Android");
    web.loadUrl(PAGE);
  }

  @JavascriptInterface
  public void send(String payload) {
    worker.execute(
        () -> {
          int id = 0;
          try {
            JSONObject msg = new JSONObject(payload);
            id = msg.optInt("id", 0);
            switch (msg.getString("op")) {
              case "scan":
                runOnUiThread(this::scan);
                return;
              case "clear":
                JSONObject db = devices();
                String remove = msg.getString("device");
                db.getJSONObject("items").remove(remove);
                if (remove.equals(db.optString("active"))) db.put("active", "");
                session(db);
                reply(-2, 200, directory(db));
                return;
              case "init":
                reply(-2, 200, directory(devices()));
                return;
              case "call":
                call(id, msg);
                return;
              default:
                return;
            }
          } catch (Exception e) {
            reply(id, 0, "No se pudo verificar el dispositivo o la conexión.");
          }
        });
  }

  void reply(int id, int status, String body) {
    runOnUiThread(
        () ->
            web.evaluateJavascript(
                "window.nativeResult(" + id + "," + status + "," + JSONObject.quote(body) + ")",
                null));
  }

  JSONObject session(JSONObject value) throws Exception {
    KeyStore ks = KeyStore.getInstance("AndroidKeyStore");
    ks.load(null);
    if (!ks.containsAlias(KEY)) {
      KeyGenerator kg = KeyGenerator.getInstance("AES", "AndroidKeyStore");
      kg.init(
          new KeyGenParameterSpec.Builder(
                  KEY, KeyProperties.PURPOSE_ENCRYPT | KeyProperties.PURPOSE_DECRYPT)
              .setBlockModes("GCM")
              .setEncryptionPaddings("NoPadding")
              .build());
      kg.generateKey();
    }
    Key key = ks.getKey(KEY, null);
    Cipher c = Cipher.getInstance("AES/GCM/NoPadding");
    android.content.SharedPreferences prefs = getSharedPreferences(KEY, 0);
    if (value != null) {
      c.init(Cipher.ENCRYPT_MODE, key);
      prefs
          .edit()
          .putString(
              "data",
              android.util.Base64.encodeToString(c.doFinal(value.toString().getBytes(UTF_8)), 2))
          .putString("iv", android.util.Base64.encodeToString(c.getIV(), 2))
          .apply();
      return value;
    }
    if (!prefs.contains("data")) return null;
    c.init(
        Cipher.DECRYPT_MODE,
        key,
        new GCMParameterSpec(128, android.util.Base64.decode(prefs.getString("iv", ""), 2)));
    return new JSONObject(
        new String(c.doFinal(android.util.Base64.decode(prefs.getString("data", ""), 2)), UTF_8));
  }

  static String hex(byte[] data) {
    StringBuilder b = new StringBuilder();
    for (byte v : data) b.append(String.format(java.util.Locale.ROOT, "%02x", v & 255));
    return b.toString();
  }

  // Only the encrypted store sees credentials. Migrate the single alpha.1 session
  // without changing its AndroidKeyStore key or asking the owner to pair again.
  JSONObject devices() throws Exception {
    JSONObject old = session(null);
    if (old != null && old.has("items")) return old;
    JSONObject items = new JSONObject();
    String active = "";
    if (old != null) {
      active = old.getString("pin");
      items.put(active, old.put("kind", "pc").put("name", "Mi PC"));
    }
    return session(new JSONObject().put("active", active).put("items", items));
  }

  String directory(JSONObject db) throws Exception {
    JSONObject items = db.getJSONObject("items");
    JSONArray list = new JSONArray();
    java.util.Iterator<String> keys = items.keys();
    while (keys.hasNext()) {
      JSONObject entry = items.getJSONObject(keys.next());
      list.put(
          new JSONObject()
              .put("id", entry.getString("pin"))
              .put("kind", entry.getString("kind"))
              .put("name", entry.getString("name"))
              .put("uid", entry.optString("uid"))
              .put("ip", new URL(entry.getString("url")).getHost()));
    }
    return new JSONObject().put("active", db.optString("active")).put("items", list).toString();
  }

  static String endpoint(String ip) throws Exception {
    if (!ip.matches("[0-9]{1,3}([.][0-9]{1,3}){3}")) throw new IOException();
    InetAddress addr = InetAddress.getByName(ip);
    if (!addr.isSiteLocalAddress() || !addr.getHostAddress().equals(ip)) throw new IOException();
    return "https://" + ip + ":47371/api";
  }

  void call(int id, JSONObject msg) throws Exception {
    String body = msg.getString("body"), link = msg.optString("link");
    JSONObject command = new JSONObject(body);
    String op = command.getString("op");
    if (op.equals("pair") != !link.isEmpty()) throw new IOException();
    JSONObject db = devices(), items = db.getJSONObject("items"), s;
    if (!link.isEmpty()) {
      if (!link.matches("https://[0-9.]+:47371/#(esp32[.])?[0-9a-f]{64}[.][0-9a-f]{64}"))
        throw new IOException();
      URL u = new URL(link);
      boolean esp = u.getRef().startsWith("esp32.");
      String fingerprint = u.getRef().substring(esp ? 6 : 0, esp ? 70 : 64);
      if (items.has(fingerprint)) {
        reply(id, 409, "Ya está vinculado. Selecciónalo en Mis dispositivos.");
        return;
      }
      byte[] random = new byte[32];
      new SecureRandom().nextBytes(random);
      s =
          new JSONObject()
              .put("url", endpoint(u.getHost()))
              .put("pin", fingerprint)
              .put("kind", esp ? "esp32" : "pc")
              .put("name", esp ? "ESP32" : "PC")
              .put("token", hex(random));
    } else s = items.optJSONObject(msg.getString("device"));
    if (s == null) {
      reply(id, 403, "Dispositivo sin vincular");
      return;
    }
    final boolean board = s.getString("kind").equals("esp32");
    String ip = msg.optString("ip");
    if (!ip.isEmpty() && !(board && op.equals("status"))) throw new IOException();
    if (board
        && link.isEmpty()
        && !op.equals("status")
        && !op.equals("forget")
        && !s.getString("uid").equals(command.optString("device_id"))) throw new IOException();
    final String pin = s.getString("pin");
    X509TrustManager trust =
        new X509TrustManager() {
          public X509Certificate[] getAcceptedIssuers() {
            return new X509Certificate[0];
          }

          public void checkClientTrusted(X509Certificate[] chain, String auth)
              throws CertificateException {
            throw new CertificateException();
          }

          public void checkServerTrusted(X509Certificate[] chain, String auth)
              throws CertificateException {
            try {
              if (chain.length != 1
                  || !hex(MessageDigest.getInstance("SHA-256").digest(chain[0].getEncoded()))
                      .equals(pin)) throw new CertificateException();
              chain[0].checkValidity();
            } catch (GeneralSecurityException e) {
              throw new CertificateException(e);
            }
          }
        };
    SSLContext context = SSLContext.getInstance("TLS");
    context.init(null, new TrustManager[] {trust}, null);
    HttpsURLConnection c =
        (HttpsURLConnection)
            new URL(ip.isEmpty() ? s.getString("url") : endpoint(ip))
                .openConnection(Proxy.NO_PROXY);
    c.setSSLSocketFactory(context.getSocketFactory());
    // A board can move from its setup AP to DHCP. Keep the exact DER pin
    // and verify the fixed DNS identity in its SAN on either network.
    if (board)
      c.setHostnameVerifier(
          (host, tls) -> {
            try {
              X509Certificate peer = (X509Certificate) tls.getPeerCertificates()[0];
              if (!hex(MessageDigest.getInstance("SHA-256").digest(peer.getEncoded())).equals(pin))
                return false;
              for (java.util.List<?> san : peer.getSubjectAlternativeNames()) {
                if (Integer.valueOf(2).equals(san.get(0)) && "freehands.local".equals(san.get(1)))
                  return true;
              }
            } catch (Exception ignored) {
            }
            return false;
          });
    c.setInstanceFollowRedirects(false);
    c.setFixedLengthStreamingMode(body.getBytes(UTF_8).length);
    c.setRequestProperty("Connection", "close");
    c.setConnectTimeout(3500);
    c.setReadTimeout(25500);
    c.setRequestMethod("POST");
    c.setRequestProperty("Authorization", "Bearer " + s.getString("token"));
    c.setRequestProperty("Content-Type", "application/json");
    c.setDoOutput(true);
    try (OutputStream out = c.getOutputStream()) {
      out.write(body.getBytes(UTF_8));
    }
    int status = c.getResponseCode();
    try (InputStream in = status >= 400 ? c.getErrorStream() : c.getInputStream()) {
      ByteArrayOutputStream buf = new ByteArrayOutputStream();
      byte[] chunk = new byte[2048];
      int n;
      while ((n = in.read(chunk)) != -1) {
        if (buf.size() + n > 65536) throw new IOException();
        buf.write(chunk, 0, n);
      }
      String response = new String(buf.toByteArray(), UTF_8);
      if (status == 200 && (op.equals("pair") || op.equals("status"))) {
        JSONObject info = new JSONObject(response);
        if (board) {
          String uid = info.getString("device_id");
          if (!info.getString("device_type").equals("esp32")
              || !uid.matches("[0-9a-f]{16}")
              || (link.isEmpty() && !uid.equals(s.getString("uid")))) throw new IOException();
          s.put("uid", uid);
        } else if (!info.optString("device_type", "pc").equals("pc")) throw new IOException();
        String name = info.optString("name", s.optString("name"));
        if (!link.isEmpty()
            || !ip.isEmpty()
            || !name.equals(s.getString("name"))
            || !pin.equals(db.optString("active"))) {
          s.put("name", name);
          if (!ip.isEmpty()) s.put("url", endpoint(ip));
          items.put(pin, s);
          session(db.put("active", pin));
        }
      }
      reply(id, status, response);
    } finally {
      c.disconnect();
    }
  }

  @SuppressWarnings("deprecation")
  void scan() {
    if (checkSelfPermission(android.Manifest.permission.CAMERA) != 0) {
      requestPermissions(new String[] {android.Manifest.permission.CAMERA}, 1);
      return;
    }
    if (preview != null) return;
    preview = new SurfaceView(this);
    root.addView(preview);
    preview
        .getHolder()
        .addCallback(
            new SurfaceHolder.Callback() {
              public void surfaceCreated(SurfaceHolder holder) {
                try {
                  camera = Camera.open();
                  camera.setDisplayOrientation(90);
                  camera.setPreviewDisplay(holder);
                  Camera.Parameters p = camera.getParameters();
                  if (p.getSupportedFocusModes().contains("continuous-picture"))
                    p.setFocusMode("continuous-picture");
                  camera.setParameters(p);
                  camera.setPreviewCallback(
                      (bytes, cam) -> {
                        if (camera == null) return;
                        Camera.Size z = cam.getParameters().getPreviewSize();
                        try {
                          LuminanceSource l =
                              new PlanarYUVLuminanceSource(
                                  bytes, z.width, z.height, 0, 0, z.width, z.height, false);
                          String result =
                              new QRCodeReader()
                                  .decode(new BinaryBitmap(new HybridBinarizer(l)))
                                  .getText();
                          if (result.startsWith("https://")) {
                            stopScan();
                            reply(-1, 200, result);
                          }
                        } catch (Exception ignored) {
                        }
                      });
                  camera.startPreview();
                } catch (Exception e) {
                  stopScan();
                  Toast.makeText(Main.this, "Usa el enlace del QR", Toast.LENGTH_SHORT).show();
                }
              }

              public void surfaceChanged(SurfaceHolder h, int f, int w, int z) {}

              public void surfaceDestroyed(SurfaceHolder h) {
                stopScan();
              }
            });
  }

  public void onRequestPermissionsResult(int request, String[] p, int[] result) {
    if (result.length > 0 && result[0] == 0) scan();
  }

  void stopScan() {
    if (camera != null) {
      camera.setPreviewCallback(null);
      camera.release();
      camera = null;
    }
    if (preview != null) {
      SurfaceView old = preview;
      preview = null;
      root.removeView(old);
    }
  }

  public void onBackPressed() {
    if (preview != null) stopScan();
    else super.onBackPressed();
  }

  protected void onPause() {
    stopScan();
    super.onPause();
  }

  protected void onDestroy() {
    worker.shutdownNow();
    web.destroy();
    super.onDestroy();
  }
}
