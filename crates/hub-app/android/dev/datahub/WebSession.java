package dev.datahub;

import android.app.Activity;
import android.app.Dialog;
import android.content.DialogInterface;
import android.graphics.Color;
import android.os.Handler;
import android.os.Looper;
import android.view.View;
import android.view.ViewGroup;
import android.view.WindowManager;
import android.webkit.CookieManager;
import android.webkit.RenderProcessGoneDetail;
import android.webkit.ValueCallback;
import android.webkit.WebResourceError;
import android.webkit.WebResourceRequest;
import android.webkit.WebResourceResponse;
import android.webkit.WebSettings;
import android.webkit.WebView;
import android.webkit.WebViewClient;
import android.widget.Button;
import android.widget.LinearLayout;
import android.widget.TextView;

import java.util.HashMap;
import java.util.Map;

/**
 * One browser page that stays open for a whole job: the phone's own browser engine on the phone's own
 * connection. It only knows how to open an address, run a script and show itself; every decision (what to
 * open, when a page is ready, when to give up) is made in Rust ({@code matchhub::harvest}).
 *
 * The WebView lives on the main thread. Rust calls the public methods from a worker thread: they post to the
 * main thread and return at once, and answers are picked up with {@link #take(int)}.
 * Built to DEX by scripts/build_webview_dex.sh (no lambdas).
 */
public final class WebSession {
    private final Activity activity;
    private final Handler main = new Handler(Looper.getMainLooper());
    private final Map<Integer, String> answers = new HashMap<Integer, String>();
    private WebView web;
    private Dialog dialog;
    private boolean hiding;
    private boolean desktop;
    private boolean over;
    private int next;
    private volatile String failure = "";
    private volatile String token = "";
    private volatile boolean dismissed;

    public WebSession(Activity activity) {
        this.activity = activity;
    }

    /** Opens an address. The screen stays on from the first page until {@link #close()}. */
    public void open(final String url) {
        failure = "";
        dismissed = false;
        token = ""; // the one of the page before belongs to another league
        main.post(new Runnable() {
            public void run() {
                if (over) {
                    return;
                }
                try {
                    if (web == null) {
                        build();
                    }
                    web.loadUrl(url);
                } catch (Throwable t) {
                    failure = "The phone's browser engine (Android System WebView) could not start: " + t;
                }
            }
        });
    }

    /** Runs a script in the page; its value arrives as JSON under the returned number. */
    public int eval(final String script) {
        final int id;
        synchronized (answers) {
            id = ++next;
        }
        main.post(new Runnable() {
            public void run() {
                if (web == null) {
                    answer(id, "null");
                    return;
                }
                web.evaluateJavascript(script, new ValueCallback<String>() {
                    public void onReceiveValue(String value) {
                        answer(id, value == null ? "null" : value);
                    }
                });
            }
        });
        return id;
    }

    private void answer(int id, String value) {
        synchronized (answers) {
            answers.put(id, value);
        }
    }

    /** The answer of a script, or null while it is not there yet. */
    public String take(int id) {
        synchronized (answers) {
            return answers.remove(id);
        }
    }

    /** Why the last page did not load, or an empty string. */
    public String failure() {
        return failure;
    }

    /** The model-last-mode header the page's own requests carry, or an empty string. */
    public String token() {
        return token;
    }

    /** True when the person closed the page that was shown to them. */
    public String dismissed() {
        return dismissed ? "yes" : "";
    }

    /** Phone or desktop version of the site, like the "Desktop site" switch of a browser. */
    public void desktop(final boolean on) {
        main.post(new Runnable() {
            public void run() {
                desktop = on;
                if (web != null) {
                    agent();
                }
            }
        });
    }

    /** Shows the page to the person (a site that wants to see a human), or hides it again. */
    public void ask(final boolean on, final String why) {
        main.post(new Runnable() {
            public void run() {
                try {
                    if (on) {
                        show(why);
                    } else {
                        hide();
                    }
                } catch (Throwable t) {
                    dismissed = on;
                }
            }
        });
    }

    /** Ends the job and frees the browser. Safe to call more than once. */
    public void close() {
        main.post(new Runnable() {
            public void run() {
                over = true;
                hide();
                drop();
                activity.getWindow().clearFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON);
                CookieManager.getInstance().flush();
            }
        });
    }

    private void build() {
        activity.getWindow().addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON);
        web = new WebView(activity);
        WebSettings s = web.getSettings();
        s.setJavaScriptEnabled(true);
        s.setDomStorageEnabled(true);
        s.setBlockNetworkImage(true); // figures are read, pictures are not
        agent();
        web.setWebViewClient(new WebViewClient() {
            public void onReceivedError(WebView view, WebResourceRequest request, WebResourceError error) {
                if (request.isForMainFrame()) {
                    failure = "The page did not load: " + error.getDescription();
                }
            }

            public WebResourceResponse shouldInterceptRequest(WebView view, WebResourceRequest request) {
                for (Map.Entry<String, String> h : request.getRequestHeaders().entrySet()) {
                    if ("model-last-mode".equalsIgnoreCase(h.getKey()) && h.getValue() != null) {
                        token = h.getValue();
                    }
                }
                return null;
            }

            public boolean onRenderProcessGone(WebView view, RenderProcessGoneDetail detail) {
                failure = "The phone's browser engine stopped (out of memory)";
                hide();
                drop();
                return true;
            }
        });
        // a page nobody looks at still needs a size to lay itself out
        int w = activity.getResources().getDisplayMetrics().widthPixels;
        int h = activity.getResources().getDisplayMetrics().heightPixels;
        web.measure(View.MeasureSpec.makeMeasureSpec(w, View.MeasureSpec.EXACTLY), View.MeasureSpec.makeMeasureSpec(h, View.MeasureSpec.EXACTLY));
        web.layout(0, 0, w, h);
        web.onResume();
    }

    private void agent() {
        WebSettings s = web.getSettings();
        s.setUserAgentString(desktop ? desktopAgent(WebSettings.getDefaultUserAgent(activity)) : null);
        s.setUseWideViewPort(desktop);
        s.setLoadWithOverviewMode(desktop);
    }

    /** What Chrome on the phone sends for "Desktop site": its own version, on a computer. */
    private static String desktopAgent(String own) {
        int i = own.indexOf("Chrome/");
        String version = "120";
        if (i >= 0) {
            int end = i + 7;
            while (end < own.length() && Character.isDigit(own.charAt(end))) {
                end++;
            }
            version = own.substring(i + 7, end);
        }
        return "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/" + version + ".0.0.0 Safari/537.36";
    }

    private void show(String why) {
        if (web == null || dialog != null) {
            return;
        }
        web.getSettings().setBlockNetworkImage(false);
        float dp = activity.getResources().getDisplayMetrics().density;
        LinearLayout box = new LinearLayout(activity);
        box.setOrientation(LinearLayout.VERTICAL);
        box.setBackgroundColor(Color.rgb(18, 18, 18));
        // clear of the status bar and the navigation bar, which newer Androids draw over a window
        box.setPadding(0, (int) (40 * dp), 0, (int) (48 * dp));
        TextView text = new TextView(activity);
        text.setText(why);
        text.setTextColor(Color.WHITE);
        text.setTextSize(16);
        text.setPadding((int) (16 * dp), (int) (12 * dp), (int) (16 * dp), (int) (12 * dp));
        box.addView(text);
        box.addView(web, new LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, 0, 1f));
        Button stop = new Button(activity);
        stop.setText("Stop fetching");
        stop.setOnClickListener(new View.OnClickListener() {
            public void onClick(View v) {
                if (dialog != null) {
                    dialog.cancel();
                }
            }
        });
        box.addView(stop);
        dialog = new Dialog(activity, android.R.style.Theme_Black_NoTitleBar);
        dialog.setContentView(box);
        dialog.setOnDismissListener(new DialogInterface.OnDismissListener() {
            public void onDismiss(DialogInterface d) {
                if (!hiding) {
                    dismissed = true;
                    hide();
                }
            }
        });
        dialog.show();
    }

    private void hide() {
        Dialog d = dialog;
        dialog = null;
        if (d == null) {
            return;
        }
        hiding = true;
        if (web != null) {
            if (web.getParent() instanceof ViewGroup) {
                ((ViewGroup) web.getParent()).removeView(web);
            }
            web.getSettings().setBlockNetworkImage(true);
        }
        try {
            d.dismiss();
        } catch (Throwable ignored) {
        }
        // the dismiss listener runs as a message of its own
        main.post(new Runnable() {
            public void run() {
                hiding = false;
            }
        });
    }

    private void drop() {
        WebView w = web;
        web = null;
        if (w != null) {
            try {
                w.stopLoading();
                w.destroy();
            } catch (Throwable ignored) {
            }
        }
    }
}
