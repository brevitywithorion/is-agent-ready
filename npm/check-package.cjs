'use strict'
const assert = require('node:assert/strict')
const fs = require('node:fs')
const { execFileSync } = require('node:child_process')
const { version } = require('./package.json')
const targets = ['darwin-arm64', 'darwin-x64', 'linux-arm64', 'linux-x64', 'win32-x64']
assert.deepEqual(fs.readdirSync('binaries').sort(), targets)
for (const target of targets) {
  const dir = 'binaries/' + target
  const exe = 'is-agent-ready' + (target === 'win32-x64' ? '.exe' : '')
  assert.deepEqual(fs.readdirSync(dir), [exe])
  const path = dir + '/' + exe
  assert.ok(fs.lstatSync(path).isFile() && fs.statSync(path).size > 100000)
  fs.chmodSync(path, 0o755)
}
assert.equal(execFileSync(process.execPath, ['bin/is-agent-ready.cjs', '--version'], {encoding:'utf8'}).trim(), 'is-agent-ready ' + version)
