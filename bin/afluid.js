#!/usr/bin/env node
'use strict';

const { spawn } = require('node:child_process');
const fs = require('node:fs');

async function main() {
    const installer = require('../scripts/install.js');
    let binary = installer.binaryPath();
    if (!fs.existsSync(binary)) {
        binary = await installer.ensureBinary();
    }

    const child = spawn(binary, process.argv.slice(2), { stdio: 'inherit' });
    child.on('error', (error) => {
        console.error(`afluid: failed to start: ${error.message}`);
        process.exit(1);
    });
    child.on('exit', (code, signal) => {
        if (signal) {
            process.kill(process.pid, signal);
        } else {
            process.exit(code === null ? 1 : code);
        }
    });
}

main().catch((error) => {
    console.error(`afluid: ${error.message}`);
    process.exit(1);
});
