---
title: Everywhere
order: 6
since: 1.1.0
---

# Everywhere

Arcade's actions show up in your file manager's right-click menu, so you can compress, extract, convert or read text
from a file without opening the app first. Tools ships a small companion program, the **Arcade helper**, that does
this. Tools starts it at login and keeps it up to date; you don't install it separately.

## Using it

Right-click one or more files and choose **Arcade…** (or a pinned action, below). Arcade lists only the actions that
fit the files you picked, from the apps you have installed. Some actions ask a question or two first; the rest start
right away.

A small progress window shows each job. You can minimise it, cancel a job, and open the result or show it in its
folder when it's done. It closes by itself a few seconds after the last job finishes, unless the pointer is on it.

If an action needs an app you don't have, Arcade says which one and offers to install it through Tools. Tools always
asks first.

## Where it works

| System | Where |
|---|---|
| Linux | "Open With" in every file manager, plus Files (Nautilus), Caja, Dolphin, Nemo and Thunar menus |
| Windows | File Explorer's right-click menu (under "Show more options" on Windows 11) |
| macOS | Finder: right-click → Quick Actions (and the Services menu), one entry for "Arcade…" and one per pinned action |

In browsers (Chrome, Chromium, Edge, Brave, Vivaldi, Firefox, Zen, LibreWolf), the **Arcade extension** brings the
same actions to pictures, links, videos, selected text and pages. Tools sets it up for you (below).

## Adding Arcade to your browser

Open **Everywhere** in Tools. Under **Browsers** there is one row for each browser on this computer. Click
**Add to <browser>**. Browsers never let a program add an extension on its own, so there is always one step left for
you, and the row shows what it is.

**Firefox, Zen and LibreWolf.** Tools downloads the Arcade add-on (signed by Mozilla) and opens it in that browser.
The browser asks **Add Arcade?** Click **Add**. That's all; the add-on keeps itself up to date.

**Chrome, Chromium, Edge, Brave and Vivaldi.** Tools downloads the extension, unpacks it into a folder it keeps,
copies the folder's path, and opens a page in that browser with the three steps left (browsers don't let programs
open their extensions page for you):

1. Go to the extensions page: `chrome://extensions` (Edge: `edge://extensions`, Brave: `brave://extensions`,
   Vivaldi: `vivaldi://extensions`). The page has a Copy button for it.
2. Turn on **Developer mode** (a switch at the top right; in Edge, on the left).
3. Click **Load unpacked**. In the folder picker, paste the path (press Ctrl+L first on Linux, or Cmd+Shift+G on a
   Mac) and click **Select**.

The extension is the same in every Chromium browser, so if one browser has it already, the others use the same
folder. To update it later, click **Add again** in Tools: it unpacks the new version into the same folder, and the
browser picks it up when it restarts (or press the extension's reload button on its extensions page).

When the extension is added, the row in Tools turns to **Connected**, with the extension's version. The extension's
own settings page has **Test connection**, which checks the same thing from the browser's side.

**If it doesn't connect:** make sure the Arcade helper is running (the first row on the Everywhere page; click
**Start** if it isn't), then click **Test connection** in the extension's settings. On Linux, a browser installed as a
Flatpak or Snap is sandboxed and can't start the helper; use the browser's regular package instead.

**Doing it by hand:** the extension is also on its release page,
<https://github.com/qa-p1/Arcade-browser/releases/latest>. Chromium browsers: unzip
`Arcade-browser-chromium-<version>.zip` into a folder you keep and follow steps 1–3 above. Firefox and Zen: open
`Arcade-browser-firefox-<version>.xpi` in the browser (drag it onto a window) and click **Add**.

## The Everywhere page

Open **Everywhere** in Tools to:

- see whether the helper is running, start it if not, and see which file managers it reached;
- add the Arcade extension to each browser and see which ones are **Connected**;
- **pin** up to 8 actions so they show at the top level of the menu, in the order you set (everything else stays
  under "Arcade…");
- choose the folder results are saved to, or have the progress window **ask every time**;
- pick a default when two apps can do the same job. Until you pick one, the menu shows both. You can also choose
  **Always use this** in the menu itself.

## Removing it

Uninstalling Tools removes the helper, its menu entries and its browser connections. Menu entries you added yourself
(for example your own Thunar actions) are left alone.
