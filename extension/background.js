let port = null;

function connect() {
  console.log("[FFTH] Connecting to native host...");

  try {
    port = browser.runtime.connectNative("com.ff.tabs");
    console.log("[FFTH] Connected!");
  } catch (err) {
    console.error("[FFTH] Failed to connect:", err);
    return;
  }

  port.onMessage.addListener(async (msg) => {
    console.log("[FFTH] Received message:", msg);

    if (msg.action === "get_tabs") {
      const tabs = await browser.tabs.query({});
      const allWindows = await browser.windows.getAll();

      const windowBounds = {};
      for (const win of allWindows) {
        windowBounds[win.id] = { left: win.left, top: win.top, width: win.width, height: win.height };
      }

      const simplified = tabs.map(t => ({
        id: t.id,
        windowId: t.windowId,
        title: t.title || "",
        url: t.url || "",
	      favIconUrl: t.favIconUrl || "",
        windowBounds: windowBounds[t.windowId] || null
      }));
      console.log("[FFTH] Sending tabs:", simplified.length);
      port.postMessage({ type: "tabs", data: simplified });
    }

    else if (msg.action === "switch_tab") {
      console.log("[FFTH] Switching to tab:", msg.tabId, "window:", msg.windowId);
      try {
        await browser.tabs.update(msg.tabId, { active: true });
        await browser.windows.update(msg.windowId, { focused: true });

        const win = await browser.windows.get(msg.windowId);
        port.postMessage({
          type: "switched",
          windowBounds: { left: win.left, top: win.top, width: win.width, height: win.height }
        });
      } catch (err) {
        console.error("[FFTH] Switch error:", err);
        port.postMessage({ type: "error", message: err.message });
      }
    }
  });

  port.onDisconnect.addListener(() => {
    console.log("[FFTH] Disconnected, error:", browser.runtime.lastError);
    port = null;
    setTimeout(connect, 1000);
  });
}

connect();
