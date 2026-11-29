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

The extension needs Arcade Tools 1.1.4 or later on the same computer: Tools installs the Arcade helper the extension
talks to. Pick your browser below. Every way ends the same: the browser's row on Tools' **Everywhere** page turns to
**Connected**, with the extension's version.

### Firefox, Zen, LibreWolf

- **From Tools (easiest):** open **Everywhere**, find the browser under **Browsers** and click **Add to Firefox** (or
  Zen, LibreWolf). Tools downloads the add-on and opens it in that browser, which asks **Add Arcade?** Click **Add**.
- **By hand:** download `Arcade-browser-firefox-<version>.xpi` from
  <https://github.com/qa-p1/Arcade-browser/releases/latest>, drag it onto a browser window and click **Add**.

Mozilla has signed the add-on, so the browser keeps it, and it updates itself from that release page. Nothing to do
later.

### Chrome, Chromium, Edge, Brave, Vivaldi

The extension isn't in the Chrome Web Store, so these browsers load it from a folder ("unpacked"). Browsers don't let
a program do that for you, so three clicks are yours.

**With Tools (easiest):**

1. In Tools, open **Everywhere**, find the browser under **Browsers** and click **Add to <browser>**. Tools downloads the
   extension, unpacks it into a folder it keeps, copies that folder's path and opens a page in the browser with the
   steps below.
2. Go to the extensions page: `chrome://extensions` (Edge: `edge://extensions`, Brave: `brave://extensions`,
   Vivaldi: `vivaldi://extensions`). Type it in the address bar; the page Tools opened has a Copy button for it.
3. Turn on **Developer mode** (a switch at the top right; in Edge, on the left).
4. Click **Load unpacked**. In the folder picker, paste the path (press Ctrl+L first on Linux, or Cmd+Shift+G on a
   Mac) and click **Select**.

**By hand:** download `Arcade-browser-chromium-<version>.zip` from
<https://github.com/qa-p1/Arcade-browser/releases/latest>, unzip it into a folder you'll keep (the browser loads it
from there every time it starts, so don't delete it), then do steps 2–4 with that folder.

**Updating:** unpacked extensions don't update by themselves. When a new version is out, click **Add again** in Tools:
it unpacks the new version into the same folder, and the browser picks it up when it restarts (or press the
extension's reload button on its extensions page). By hand: unzip the new version over the same folder, then reload.

The extension is the same in every Chromium browser, so if one browser has it already, the others can load the same
folder.

### If it doesn't connect

1. Make sure the Arcade helper is running: it's the first row on the **Everywhere** page; click **Start** if it isn't.
2. In the extension's settings (right-click the Arcade button → **Options**; Firefox: **Manage extension** →
   **Preferences**), click **Test connection**. It says what's wrong and what to do.
3. On Linux, a browser installed as a Flatpak or Snap is sandboxed and can't start the helper; use the browser's
   regular package instead.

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
