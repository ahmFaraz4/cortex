// Cortex – start-up entry (package.json "main").
// Runs electron/main.js either from the installed app or, if a newer app update was downloaded, from
// ~/Cortex/.electron/app-updates/<version>/ (see appupdate.js). This file and appupdate.js are only replaced by a
// full install, so keep them small and the interface to main.js (global.cortexBoot) backwards compatible.
const {app} = require('electron');
const path = require('path'), fs = require('fs'), os = require('os');

const PACKAGED_DIR = path.join(__dirname, '..');
const BOOT = global.cortexBoot = {
  v:1,
  packagedDir:PACKAGED_DIR,
  packagedVersion:app.getVersion(),
  version:app.getVersion(),        // the version that actually runs (an app update may be newer than the installed app)
  appDir:PACKAGED_DIR,             // where main.js and the renderer files come from
  override:null,
  require,                         // resolves node_modules (node-pty, electron-updater) inside the installed app
  locked:false,
  markGood(){}
};

function pickOverride(){
  if (!app.isPackaged || process.env.CORTEX_NO_APP_UPDATE) return null;
  const AU = require('./appupdate.js');
  const dir = path.join(os.homedir(), 'Cortex', '.electron', 'app-updates');
  if (!fs.existsSync(dir)) return null;
  const shell = {version:BOOT.packagedVersion, electron:process.versions.electron, fingerprint:AU.shellFingerprint(PACKAGED_DIR)};
  const {pick, skipped} = AU.selectOverride({dir, shell});
  BOOT.updatesDir = dir; BOOT.skipped = skipped;
  return pick ? {...pick, AU, updatesDir:dir} : null;
}

function startPackaged(){ require('./main.js'); }

// only one Cortex: decided here, before anything else runs (main.js skips its own check when locked is set).
// The lock belongs to the userData folder, so set it first, exactly like main.js does.
try {
  const home = (!app.isPackaged && process.env.CORTEX_HOME) || os.homedir();
  fs.mkdirSync(path.join(home, 'Cortex', '.electron'), {recursive:true});
  app.setPath('userData', path.join(home, 'Cortex', '.electron'));
} catch(e) {}
if (!app.requestSingleInstanceLock()) { app.quit(); }
else {
  BOOT.locked = true;
  let o = null;
  try { o = pickOverride(); } catch(e) { console.error('app update selection failed', e); o = null; }
  if (!o) startPackaged();
  else {
    const marker = o.AU.startMarker(o.dir);
    try { fs.writeFileSync(marker, new Date().toISOString()); } catch(e) {}
    Object.assign(BOOT, {version:o.version, appDir:o.dir, override:o.version});
    let good = false;
    // anything that goes wrong before the window has loaded: remember the version as bad and restart without it
    const fail = err => {
      if (good) return;
      good = true;
      process.removeListener('uncaughtException', onErr);
      try { console.error('app update ' + o.version + ' failed to start:', err); } catch(e) {}
      o.AU.markBad(o.updatesDir, o.version);
      try { fs.rmSync(marker, {force:true}); } catch(e) {}
      app.relaunch(); app.exit(0);
    };
    const onErr = e => fail(e);
    process.on('uncaughtException', onErr);
    BOOT.markGood = () => {
      if (good) return; good = true;
      process.removeListener('uncaughtException', onErr);
      try { fs.rmSync(marker, {force:true}); } catch(e) {}
    };
    try { require(path.join(o.dir, 'electron', 'main.js')); }
    catch(e) { fail(e); }
  }
}
