import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';

const read = (path) => readFileSync(new URL('../' + path, import.meta.url), 'utf8');

test('Tauri bundles the entire VPN runtime at its canonical installed location', () => {
  const config = JSON.parse(read('src-tauri/tauri.conf.json'));
  assert.deepEqual(config.bundle.resources, {
    '../vendor/runtime/linux-x64/': 'vendor/runtime/linux-x64/'
  });
  assert.deepEqual(config.bundle.targets, ['deb', 'appimage']);
});

test('Rust loader prioritizes packaged resources and recognizes pre-fix Tauri layout', () => {
  const code = read('src-tauri/src/service.rs');
  assert.match(code, /resource_dir\(\)/);
  assert.match(code, /bundled_runtime_candidates\(&resources\)/);
  assert.match(code, /resource_root\.join\("vendor\/runtime\/linux-x64"\)/);
  assert.match(code, /resource_root\.join\("_up_\/vendor\/runtime\/linux-x64"\)/);
  assert.match(code, /verify_runtime\(&directory\)/);
  assert.doesNotMatch(code, /if\s+dir\.exists\(\)\s*&&\s*dir\.join\("xray"\)\.exists\(\)/);
});

test('package smoke test installs the package, verifies the engine and uninstalls', () => {
  const script = read('scripts/smoke-package.sh');
  assert.match(script, /apt-get install -y --fix-missing "\$deb"/);
  assert.match(script, /vendor\/runtime\/linux-x64\/xray/);
  assert.match(script, /sha256sum/);
  assert.match(script, /apt-get purge -y "\$package_name"/);
  assert.match(script, /--appimage-extract/);
  for (const name of ['xray', 'geoip.dat', 'geosite.dat']) {
    assert.ok(script.includes(name), 'missing check for ' + name);
  }
});

test('CI and release package the deb, the AppImage and their checksums', () => {
  const ci = read('.github/workflows/ci.yml');
  const release = read('.github/workflows/release.yml');
  assert.match(ci, /scripts\/smoke-package\.sh/);
  assert.match(release, /scripts\/smoke-package\.sh/);
  assert.match(ci, /dist\/\*\.deb/);
  assert.match(ci, /dist\/\*\.AppImage/);
  assert.match(release, /dist\/\*\.deb/);
  assert.match(release, /dist\/\*\.AppImage/);
  assert.match(release, /dist\/SHA256SUMS\.txt/);
  assert.doesNotMatch(ci, /\.msi|\.exe|nsis/i);
  assert.doesNotMatch(release, /\.msi|\.exe|nsis/i);
  assert.match(ci, /node --test tests\/\*\.test\.mjs/);
});

test('packaging refuses to delete or overwrite a non-empty destination', () => {
  const script = read('scripts/package-linux.sh');
  assert.match(script, /BYMEVPN_DIST_DIR/);
  assert.match(script, /Refusing to overwrite non-empty output directory/);
  assert.doesNotMatch(script, /rm -rf/);
});

test('the runtime setup pins the official Linux archive and executable', () => {
  const script = read('scripts/setup-runtime.sh');
  assert.match(script, /Xray-linux-64\.zip/);
  assert.match(script, /e4bd9119f50ae7c41658b1abd0679ae06f98bd864a2907ff33f2f2cf7081b214/);
  assert.match(script, /cc4b84d3069569f297a61f04b914f2bb37e9d202fd7b84cb50def1fc30fd40e1/);
  assert.match(script, /sha256sum --check/);
  assert.match(script, /chmod 0755/);
});
