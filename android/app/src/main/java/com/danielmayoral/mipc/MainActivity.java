package com.danielmayoral.mipc;

import android.app.Activity;
import android.app.AlertDialog;
import android.app.DownloadManager;
import android.content.Context;
import android.content.Intent;
import android.content.SharedPreferences;
import android.graphics.Color;
import android.net.Uri;
import android.net.http.SslError;
import android.os.Bundle;
import android.os.Environment;
import android.text.InputType;
import android.view.Gravity;
import android.view.View;
import android.view.ViewGroup;
import android.webkit.CookieManager;
import android.webkit.DownloadListener;
import android.webkit.SslErrorHandler;
import android.webkit.URLUtil;
import android.webkit.ValueCallback;
import android.webkit.WebChromeClient;
import android.webkit.WebResourceRequest;
import android.webkit.WebSettings;
import android.webkit.WebView;
import android.webkit.WebViewClient;
import android.widget.Button;
import android.widget.EditText;
import android.widget.LinearLayout;
import android.widget.TextView;
import android.widget.Toast;

import java.net.URI;

/**
 * MiPC para Android: wrapper WebView seguro sobre TU URL privada de Tailscale.
 *
 * La app no contiene el servidor ni tus datos: solo carga, en un WebView
 * endurecido, la misma PWA que sirve tu PC (https://tu-pc.tu-red.ts.net).
 * La sesión (contraseña + 2FA) la sigue pidiendo MiPC en tu PC.
 *
 * Seguridad:
 * - Solo HTTPS y solo hosts *.ts.net (la URL que tú configuras).
 * - Navegación encerrada en ese host; enlaces externos van al navegador.
 * - Errores SSL = carga cancelada, nunca "continuar igualmente".
 * - Sin acceso a archivos locales, sin cookies de terceros, sin HTTP en claro.
 */
public class MainActivity extends Activity {

    private static final String PREFS = "mipc";
    private static final String KEY_URL = "tailscale_url";
    private static final int REQ_FILE_CHOOSER = 1001;

    private WebView webView;
    private String configuredHost;
    private ValueCallback<Uri[]> fileChooserCallback;

    @Override
    protected void onCreate(Bundle savedInstanceState) {
        super.onCreate(savedInstanceState);

        LinearLayout root = new LinearLayout(this);
        root.setOrientation(LinearLayout.VERTICAL);
        root.setBackgroundColor(Color.parseColor("#0b0f14"));

        // Barra mínima: título + recargar + cambiar URL.
        LinearLayout bar = new LinearLayout(this);
        bar.setOrientation(LinearLayout.HORIZONTAL);
        bar.setGravity(Gravity.CENTER_VERTICAL);
        bar.setPadding(dp(16), dp(6), dp(8), dp(6));

        TextView title = new TextView(this);
        title.setText("⏻ MiPC");
        title.setTextColor(Color.WHITE);
        title.setTextSize(17);
        title.setLayoutParams(new LinearLayout.LayoutParams(
                0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f));
        bar.addView(title);

        Button reload = barButton("⟳");
        reload.setOnClickListener(v -> {
            if (webView != null) webView.reload();
        });
        bar.addView(reload);

        Button settings = barButton("⚙");
        settings.setOnClickListener(v -> askForUrl(true));
        bar.addView(settings);

        root.addView(bar);

        webView = new WebView(this);
        webView.setLayoutParams(new LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, 0, 1f));
        root.addView(webView);
        setContentView(root);

        configureWebView();

        String saved = prefs().getString(KEY_URL, null);
        if (saved != null && isValidTailscaleUrl(saved)) {
            load(saved);
        } else {
            askForUrl(false);
        }
    }

    private void configureWebView() {
        WebSettings s = webView.getSettings();
        s.setJavaScriptEnabled(true);            // la PWA de MiPC lo necesita
        s.setDomStorageEnabled(true);            // tema/ajustes de la PWA
        s.setAllowFileAccess(false);
        s.setAllowContentAccess(false);
        s.setAllowFileAccessFromFileURLs(false);
        s.setAllowUniversalAccessFromFileURLs(false);
        s.setMixedContentMode(WebSettings.MIXED_CONTENT_NEVER_ALLOW);
        s.setGeolocationEnabled(false);
        s.setSaveFormData(false);
        s.setBuiltInZoomControls(false);
        s.setDisplayZoomControls(false);
        s.setSupportMultipleWindows(false);
        s.setJavaScriptCanOpenWindowsAutomatically(false);
        s.setMediaPlaybackRequiresUserGesture(true);
        s.setSafeBrowsingEnabled(true);
        s.setUserAgentString(s.getUserAgentString() + " MiPC-Android");

        CookieManager cookies = CookieManager.getInstance();
        cookies.setAcceptCookie(true);           // sesión HttpOnly de MiPC
        cookies.setAcceptThirdPartyCookies(webView, false);

        webView.setWebViewClient(new WebViewClient() {
            @Override
            public boolean shouldOverrideUrlLoading(WebView view, WebResourceRequest request) {
                Uri uri = request.getUrl();
                if (isConfiguredHost(uri)) {
                    return false; // dentro de tu MiPC: se queda en la app
                }
                // Fuera de tu MiPC: solo https, y en el navegador del sistema.
                if ("https".equals(uri.getScheme())) {
                    try {
                        startActivity(new Intent(Intent.ACTION_VIEW, uri));
                    } catch (Exception ignored) {
                        Toast.makeText(MainActivity.this,
                                "No se pudo abrir el enlace", Toast.LENGTH_SHORT).show();
                    }
                }
                return true; // http/file/intent/... quedan bloqueados
            }

            @Override
            public void onReceivedSslError(WebView view, SslErrorHandler handler, SslError error) {
                handler.cancel(); // nunca ignorar un error de certificado
                Toast.makeText(MainActivity.this,
                        "Certificado no válido: carga cancelada", Toast.LENGTH_LONG).show();
            }
        });

        webView.setWebChromeClient(new WebChromeClient() {
            // Subir archivos a tu PC desde la app (input type=file de la PWA).
            @Override
            public boolean onShowFileChooser(WebView view,
                                             ValueCallback<Uri[]> callback,
                                             FileChooserParams params) {
                if (fileChooserCallback != null) {
                    fileChooserCallback.onReceiveValue(null);
                }
                fileChooserCallback = callback;
                Intent intent = new Intent(Intent.ACTION_GET_CONTENT);
                intent.setType("*/*");
                intent.addCategory(Intent.CATEGORY_OPENABLE);
                try {
                    startActivityForResult(
                            Intent.createChooser(intent, "Elige un archivo"), REQ_FILE_CHOOSER);
                } catch (Exception e) {
                    fileChooserCallback = null;
                    return false;
                }
                return true;
            }
            // Sin onPermissionRequest: micrófono/cámara quedan denegados.
            // El control por voz funciona en la PWA de Chrome (ver docs).
        });

        // Descargar archivos de tu PC a la carpeta Descargas, con tu sesión.
        webView.setDownloadListener((url, userAgent, contentDisposition, mimeType, length) -> {
            if (!isConfiguredHost(Uri.parse(url))) return;
            try {
                DownloadManager.Request request = new DownloadManager.Request(Uri.parse(url));
                String cookie = CookieManager.getInstance().getCookie(url);
                if (cookie != null) request.addRequestHeader("Cookie", cookie);
                request.addRequestHeader("User-Agent", userAgent);
                request.setMimeType(mimeType);
                request.setNotificationVisibility(
                        DownloadManager.Request.VISIBILITY_VISIBLE_NOTIFY_COMPLETED);
                request.setDestinationInExternalPublicDir(Environment.DIRECTORY_DOWNLOADS,
                        URLUtil.guessFileName(url, contentDisposition, mimeType));
                DownloadManager dm = (DownloadManager) getSystemService(Context.DOWNLOAD_SERVICE);
                if (dm != null) {
                    dm.enqueue(request);
                    Toast.makeText(this, "Descargando…", Toast.LENGTH_SHORT).show();
                }
            } catch (Exception e) {
                Toast.makeText(this, "No se pudo descargar", Toast.LENGTH_SHORT).show();
            }
        });
    }

    private void askForUrl(boolean changing) {
        EditText input = new EditText(this);
        input.setHint("https://tu-pc.tu-red.ts.net");
        input.setInputType(InputType.TYPE_TEXT_VARIATION_URI);
        input.setSingleLine(true);
        String saved = prefs().getString(KEY_URL, "");
        if (changing && saved != null) input.setText(saved);

        new AlertDialog.Builder(this)
                .setTitle(changing ? "Cambiar la URL de tu PC" : "Conecta con tu PC")
                .setMessage("Pega la URL privada de Tailscale que muestra MiPC en tu PC "
                        + "(https://…ts.net). Solo se aceptan direcciones .ts.net por HTTPS; "
                        + "la contraseña y el 2FA te los pedirá tu PC, no esta app.")
                .setView(input)
                .setCancelable(changing)
                .setPositiveButton("Guardar y abrir", (dialog, which) -> {
                    String url = normalize(input.getText().toString());
                    if (isValidTailscaleUrl(url)) {
                        prefs().edit().putString(KEY_URL, url).apply();
                        load(url);
                    } else {
                        Toast.makeText(this,
                                "URL no válida: debe ser https://…ts.net",
                                Toast.LENGTH_LONG).show();
                        askForUrl(changing);
                    }
                })
                .setNegativeButton(changing ? "Cancelar" : "Salir", (dialog, which) -> {
                    if (!changing) finish();
                })
                .show();
    }

    private void load(String url) {
        configuredHost = Uri.parse(url).getHost();
        webView.loadUrl(url);
    }

    private boolean isConfiguredHost(Uri uri) {
        return uri != null
                && "https".equals(uri.getScheme())
                && configuredHost != null
                && configuredHost.equals(uri.getHost());
    }

    /** Solo https://<algo>.ts.net (MagicDNS de Tailscale), sin credenciales. */
    static boolean isValidTailscaleUrl(String raw) {
        if (raw == null) return false;
        try {
            URI uri = new URI(raw.trim());
            String host = uri.getHost();
            return "https".equals(uri.getScheme())
                    && host != null
                    && host.endsWith(".ts.net")
                    && host.length() > ".ts.net".length()
                    && uri.getUserInfo() == null;
        } catch (Exception e) {
            return false;
        }
    }

    private String normalize(String raw) {
        String url = raw == null ? "" : raw.trim();
        if (!url.contains("://") && !url.isEmpty()) url = "https://" + url;
        return url;
    }

    private Button barButton(String text) {
        Button b = new Button(this);
        b.setText(text);
        b.setTextColor(Color.WHITE);
        b.setTextSize(18);
        b.setBackgroundColor(Color.TRANSPARENT);
        b.setMinWidth(dp(48));
        return b;
    }

    private SharedPreferences prefs() {
        return getSharedPreferences(PREFS, MODE_PRIVATE);
    }

    private int dp(int value) {
        return Math.round(value * getResources().getDisplayMetrics().density);
    }

    @Override
    protected void onActivityResult(int requestCode, int resultCode, Intent data) {
        super.onActivityResult(requestCode, resultCode, data);
        if (requestCode == REQ_FILE_CHOOSER && fileChooserCallback != null) {
            Uri[] result = null;
            if (resultCode == RESULT_OK && data != null && data.getData() != null) {
                result = new Uri[]{data.getData()};
            }
            fileChooserCallback.onReceiveValue(result);
            fileChooserCallback = null;
        }
    }

    @Override
    public void onBackPressed() {
        if (webView != null && webView.canGoBack()) {
            webView.goBack();
        } else {
            super.onBackPressed();
        }
    }

    @Override
    protected void onDestroy() {
        if (webView != null) {
            webView.destroy();
            webView = null;
        }
        super.onDestroy();
    }
}
