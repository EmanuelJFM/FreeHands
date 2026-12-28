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
                getSharedPreferences(KEY, 0).edit().clear().apply();
                return;
              case "init":
                reply(-2, session(null) == null ? 404 : 200, "");
                return;
              case "call":
                call(id, msg.getString("body"), msg.optString("link"));
                return;
              default:
                return;
            }
          } catch (Exception e) {
            reply(id, 0, "No se pudo verificar la PC o la conexión.");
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

  void call(int id, String body, String link) throws Exception {
    JSONObject s;
    if (!link.isEmpty()) {
      if (!link.matches("https://[0-9.]+:47371/#[0-9a-f]{64}[.][0-9a-f]{64}"))
        throw new IOException();
      URL u = new URL(link);
      if (!InetAddress.getByName(u.getHost()).isSiteLocalAddress()) throw new IOException();
      byte[] random = new byte[32];
      new SecureRandom().nextBytes(random);
      s =
          new JSONObject()
              .put("url", "https://" + u.getAuthority() + "/api")
              .put("pin", u.getRef().substring(0, 64))
              .put("token", hex(random));
    } else s = session(null);
    if (s == null) {
      reply(id, 403, "Dispositivo sin vincular");
      return;
    }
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
        (HttpsURLConnection) new URL(s.getString("url")).openConnection(Proxy.NO_PROXY);
    c.setSSLSocketFactory(context.getSocketFactory());
    c.setInstanceFollowRedirects(false);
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
      if (!link.isEmpty() && status == 200) session(s);
      reply(id, status, new String(buf.toByteArray(), UTF_8));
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
