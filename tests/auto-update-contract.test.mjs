import test from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';

const read = p => readFileSync(new URL('../' + p, import.meta.url), 'utf8');
const updater = read('src-tauri/src/updater.rs');
const main = read('src-tauri/src/main.rs');
const service = read('src-tauri/src/service.rs');
const html = read('ui/index.html');
const app = read('ui/app.js');

test('the app checks for and installs updates itself, without a browser', () => {
  assert.match(updater, /https:\/\/api\.github\.com\/repos\/Brof14\/ByMeVPN-app-Linux\/releases\/latest/);
  assert.match(updater, /\.https_only\(true\)/);
  // Checkouts may use CRLF, so no assertion may depend on bare \n.
  assert.match(updater, /#\[tauri::command\]\r?\npub async fn update_check\(\)/);
  assert.match(
    updater,
    /#\[tauri::command\]\r?\npub async fn update_install\(app: AppHandle, version: String\)/,
  );
  assert.match(main, /updater::update_check,/);
  assert.match(main, /updater::update_install/);
  // The package only installs after the checksum published beside it matches.
  assert.match(updater, /if actual != expected \{/);
  // Linux installs the AppImage it is running from, and uses pkexec for a
  // package-managed install, instead of a Windows NSIS silent switch.
  assert.match(updater, /install_appimage\(&path\)/);
  assert.match(updater, /Command::new\("pkexec"\)\s*\n\s*\.args\(\["dpkg", "-i"\]\)/);
  assert.doesNotMatch(updater, /setup\.exe|INSTALLER_SUFFIX|\.arg\("\/S"\)/);
  assert.doesNotMatch(updater, /open_external_url|shell\.open/);
});

test('background updates are on by default and can be switched off', () => {
  assert.match(service, /"backgroundUpdates": true,/);
  assert.match(service, /\| "backgroundUpdates" \|/);
  assert.match(html, /id="set-background-updates" checked/);
  assert.match(html, /data-i18n="background_updates_title"/);
  assert.match(app, /handleSettingChange\('backgroundUpdates'/);
  assert.match(app, /if \(state\.settings\.backgroundUpdates === false\) return;/);
  assert.match(app, /setInterval\(\(\) => \{ void checkForUpdates\(\); \}, UPDATE_CHECK_INTERVAL_MS\)/);
});

test('an available update is offered in the app, never in a GitHub page', () => {
  assert.match(html, /id="update-banner"/);
  assert.match(html, /id="btn-update-install"/);
  assert.match(html, /id="btn-update-later"/);
  assert.match(html, /id="btn-check-updates"/);
  assert.match(app, /invoke\('update_check'\)/);
  assert.match(app, /invoke\('update_install', \{ version: pendingUpdate\.version \}\)/);
  assert.match(app, /scheduleUpdateChecks\(\);/);
});
