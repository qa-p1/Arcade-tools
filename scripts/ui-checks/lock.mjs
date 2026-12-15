// Behaviour lock for UI findings (docs/v1/audit/tools.md). A scenario named "KNOWN BUG <id>: ..." must FAIL while
// the bug is there; the harness reports XFAIL, and XPASS (a failure) once it is fixed, so the name has to change
// with the fix (docs/v1/DECISIONS.md D3).
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const assert = (ok, message) => { if (!ok) throw new Error(message); };

async function openDetails(page) {
  await page.click('#tab-apps');
  await page.locator('.app-card .title-button').first().click();
  await page.waitForSelector('.catalog-detail', { timeout: 5000 });
}

export default {
  async 'Home never samples usage: process state is not on Home (TL-8, plan move 3)'(page) {
    await page.click('#tab-home');
    await sleep(1500);
    const count = await page.evaluate(() => window.__mock.calls.filter(([c]) => c === 'dashboard').length);
    assert(count === 0, `Home asked for ${count} usage samples`);
  },
  async 'Back to apps returns from the details page'(page) {
    await openDetails(page);
    await page.click('.back-button');
    await sleep(200);
    assert(await page.locator('.catalog-detail').count() === 0, 'still on the details page');
  },
  async 'Details agree with the last update check (RD-TOOLS-3)'(page) {
    await page.evaluate(() => {
      const m = window.__mock;
      const latest = { latestVersion: '1.0.0', updateAvailable: false, heldBack: false, reason: null, error: null, cache: null };
      m.state.updates = {
        schema: 1, lastCheck: Date.now() / 1000 - 60, lastSuccess: Date.now() / 1000 - 60, lastFailure: null,
        apps: Object.fromEntries(m.state.apps.map((a) => [a.id, { installedVersion: '1.0.0', channel: 'stable', latest: { stable: latest }, updateAvailable: false, heldBack: false, reason: null }])),
      };
      m.emit('updates-changed', m.state.updates);
    });
    await sleep(200);
    await openDetails(page);
    const facts = await page.textContent('.catalog-detail .facts');
    const actions = await page.textContent('.catalog-detail .detail-actions');
    assert(facts.includes('Latest') && facts.includes('v1.0.0') && !facts.includes('Not checked'), facts);
    assert(actions.includes('Up to date') && !/Update/.test(actions), actions);
  },
  async 'Home names Arcade Tools in health notices (TL-12)'(page) {
    await page.evaluate(() => {
      const m = window.__mock;
      m.on('health', () => [{ app: 'arcade.tools', kind: 'shortcut_conflict', path: null, reason: 'Super+V is claimed by two apps.', fixAction: 'open_shortcuts', canFix: true }]);
    });
    await page.click('#tab-settings');
    await page.click('#tab-home');
    await sleep(400);
    // One problem: the notice names it and offers its one fix, no list to open.
    const notice = await page.textContent('#panel-home .home-issues');
    assert(notice.includes('Arcade Tools') && !notice.includes('arcade.tools'), notice);
    assert(await page.locator('#panel-home .home-issues button', { hasText: 'Open Shortcuts' }).count() === 1, `no single fix: ${notice}`);
  },
  async 'Back up says it is working until it finishes (TL-12)'(page) {
    await page.evaluate(() => {
      const m = window.__mock;
      m.on('export_backup', () => m.later(800, { file: '/home/u/Arcade-backup.zip', apps: [] }));
    });
    await page.click('#tab-settings');
    await sleep(200);
    await page.locator('#panel-settings button', { hasText: 'Back up' }).first().click();
    await sleep(200);
    const during = await page.textContent('#panel-settings [aria-labelledby="backup-heading"]');
    assert(during.includes('Backing up'), during);
    await sleep(1000);
    const after = await page.textContent('#panel-settings [aria-labelledby="backup-heading"]');
    assert(after.includes('Saved to /home/u/Arcade-backup.zip') && !after.includes('Backing up'), after);
  },
  async 'Escape returns from the details page (TL-3)'(page) {
    await openDetails(page);
    await page.keyboard.press('Escape');
    await sleep(200);
    assert(await page.locator('.catalog-detail').count() === 0, 'Escape left the details page open');
  },
  async 'Escape returns from a guide to the guide list (TL-3)'(page) {
    await page.click('#tab-learn');
    await page.locator('#panel-learn button', { hasText: 'Read' }).first().click();
    await page.waitForSelector('#panel-learn .back-button', { timeout: 5000 });
    await page.keyboard.press('Escape');
    await sleep(200);
    assert(await page.locator('#panel-learn .back-button').count() === 0, 'Escape left the guide open');
  },
  async 'Escape clears a search before anything else (UI-2)'(page) {
    await page.click('#tab-learn');
    await page.fill('#docs-query', 'shortcut');
    await page.focus('#docs-query');
    await page.keyboard.press('Escape');
    await sleep(200);
    assert(await page.inputValue('#docs-query') === '', 'the search kept its text');
  },
  async 'Escape on a top-level page keeps the window as it is'(page) {
    await page.click('#tab-apps');
    await page.keyboard.press('Escape');
    await sleep(200);
    const tab = await page.textContent('[role="tab"][aria-selected="true"]');
    assert(/Apps/.test(tab), `the page changed to ${tab}`);
  },
  async 'About names the channel of a self-installed Tools (TL-10)'(page) {
    await page.addInitScript(() => {
      const m = window.__mock;
      m.on('tools_app', () => ({ ...m.state.apps[0], id: 'arcade.tools', name: 'Arcade Tools', version: '0.4.6', managed: false, installationClass: 'selfInstalled', channel: 'stable' }));
    });
    await page.reload({ waitUntil: 'domcontentloaded' });
    await page.waitForFunction(() => window.__mock.calls.some(([c]) => c === 'tray_ui_intent'), null, { timeout: 10000 });
    await page.click('#tab-settings');
    await sleep(300);
    const about = (await page.locator('#about-heading').locator('xpath=../..').textContent()).replace(/\s+/g, ' ');
    assert(about.includes('Stable'), `About says: ${about.slice(0, 160)}`);
  },
  async 'About says Development build only for a dev build'(page) {
    await page.addInitScript(() => {
      const m = window.__mock;
      m.on('tools_app', () => ({ ...m.state.apps[0], id: 'arcade.tools', name: 'Arcade Tools', version: '0.4.6', managed: false, installationClass: 'dev', channel: 'stable' }));
    });
    await page.reload({ waitUntil: 'domcontentloaded' });
    await page.waitForFunction(() => window.__mock.calls.some(([c]) => c === 'tray_ui_intent'), null, { timeout: 10000 });
    await page.click('#tab-settings');
    await sleep(300);
    const about = (await page.locator('#about-heading').locator('xpath=../..').textContent()).replace(/\s+/g, ' ');
    assert(about.includes('Development build'), `About says: ${about.slice(0, 160)}`);
  },
};
