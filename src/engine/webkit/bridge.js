// The functions of WebView2 that the interface uses, on top of those of WebKit.
"use strict";

window.chrome = {
  webview: Object.assign(new EventTarget(), {
    postMessage: (message) => window.webkit.messageHandlers.brume.postMessage(JSON.stringify(message)),
    receive(data) {
      this.dispatchEvent(new MessageEvent("message", { data }));
    },
  }),
};
