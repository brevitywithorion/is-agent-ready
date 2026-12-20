#!/usr/bin/env node
'use strict'
const { spawnSync } = require('node:child_process')
const { existsSync } = require('node:fs')
const { join } = require('node:path')

const platform = process.platform + '-' + process.arch
const file = process.platform === 'win32' ? 'is-agent-ready.exe' : 'is-agent-ready'
const binary = join(__dirname, '..', 'binaries', platform, file)
if (!existsSync(binary) || (process.platform === 'linux' && !process.report?.getReport().header.glibcVersionRuntime)) {
  console.error('No compatible prebuilt binary for ' + platform + '. Try cargo install --locked is-agent-ready')
  process.exit(1)
}
const result = spawnSync(binary, process.argv.slice(2), { stdio: 'inherit' })
if (result.error) console.error(result.error.message)
if (result.signal) process.kill(process.pid, result.signal)
process.exit(result.status ?? 1)
