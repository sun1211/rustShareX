// Minimal Electron lower bound for `$TS`: tray + hidden main window + 2 hidden transparent overlay windows.
// The real `$TS` app does more at start-up (history DB, IPC, native host), so its numbers can only be higher.
const { app, BrowserWindow, Tray, nativeImage } = require("electron");
const t0 = Date.now();
// The Dock icon is hidden like a tray app would.
if (app.dock) app.dock.hide();
app.whenReady().then(() => {
  const png = Buffer.alloc(32 * 32 * 4, 0);
  for (let i = 0; i < 32 * 32; i++) { png[i * 4] = 220; png[i * 4 + 1] = 120; png[i * 4 + 2] = 30; png[i * 4 + 3] = 255; }
  const tray = new Tray(nativeImage.createFromBitmap(png, { width: 32, height: 32 }));
  tray.setToolTip("rs8 electron probe");
  console.log(`TRAY_READY_MS ${Date.now() - t0}`);
  const main = new BrowserWindow({ show: false, width: 480, height: 320 });
  main.loadURL("data:text/html,<h1>ShareX probe</h1>");
  const overlays = [1, 2].map(() => {
    const w = new BrowserWindow({ show: false, transparent: true, frame: false, width: 1920, height: 1080 });
    w.loadURL("data:text/html,<body style='background:transparent'></body>");
    return w;
  });
  main.webContents.once("did-finish-load", () => console.log(`MAIN_LOADED_MS ${Date.now() - t0}`));
  global.keep = { tray, main, overlays };
});
app.on("window-all-closed", (e) => e.preventDefault());
