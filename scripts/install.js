'use strict';

const crypto = require('node:crypto');
const fs = require('node:fs');
const os = require('node:os');
const path = require('node:path');
const { execFileSync } = require('node:child_process');

const REPO = 'GraviyDev/afluid';
const PACKAGE_ROOT = path.resolve(__dirname, '..');
const VENDOR_DIR = path.join(PACKAGE_ROOT, 'vendor');

function binaryPath() {
    return path.join(VENDOR_DIR, process.platform === 'win32' ? 'afluid.exe' : 'afluid');
}

function targetPlatform() {
    const arch =
        process.arch === 'x64' ? 'x86_64' :
        process.arch === 'arm64' ? 'aarch64' :
        null;
    if (!arch) {
        throw new Error(`unsupported CPU architecture: ${process.arch}`);
    }

    const osName =
        process.platform === 'linux' ? 'linux' :
        process.platform === 'darwin' ? 'macos' :
        process.platform === 'win32' ? 'windows' :
        null;
    if (!osName) {
        throw new Error(`unsupported operating system: ${process.platform}`);
    }

    return `${osName}-${arch}`;
}

function releaseTag() {
    const override = process.env.AF_VERSION;
    if (override && override.trim()) {
        return override.trim();
    }
    return `v${require('../package.json').version}`;
}

async function download(url) {
    const response = await fetch(url, {
        headers: { 'User-Agent': 'afluid-npm-installer' },
    });
    if (!response.ok) {
        throw new Error(`failed to download ${url}: HTTP ${response.status}`);
    }
    return Buffer.from(await response.arrayBuffer());
}

function extractArchive(archivePath, destination, isZip) {
    try {
        const args = isZip
            ? ['-xf', archivePath, '-C', destination]
            : ['-xzf', archivePath, '-C', destination];
        execFileSync('tar', args, { stdio: 'pipe' });
    } catch (error) {
        if (!isZip || process.platform !== 'win32') {
            throw error;
        }
        const escape = (value) => value.replace(/'/g, "''");
        execFileSync(
            'powershell.exe',
            [
                '-NoProfile',
                '-Command',
                `Expand-Archive -LiteralPath '${escape(archivePath)}' -DestinationPath '${escape(destination)}' -Force`,
            ],
            { stdio: 'pipe' }
        );
    }
}

async function ensureBinary() {
    const platform = targetPlatform();
    const tag = releaseTag();
    const dest = binaryPath();
    const versionFile = path.join(VENDOR_DIR, '.version');

    if (
        fs.existsSync(dest) &&
        fs.existsSync(versionFile) &&
        fs.readFileSync(versionFile, 'utf8').trim() === tag
    ) {
        return dest;
    }

    const isZip = platform.startsWith('windows-');
    const asset = `afluid-${tag}-${platform}.${isZip ? 'zip' : 'tar.gz'}`;
    const baseUrl = `https://github.com/${REPO}/releases/download/${tag}`;
    const tmp = fs.mkdtempSync(path.join(os.tmpdir(), 'afluid-'));

    try {
        console.log(`Installing afluid ${tag} for ${platform}...`);

        const sumsText = (await download(`${baseUrl}/SHA256SUMS.txt`)).toString('utf8');
        const checksumLine = sumsText
            .split(/\r?\n/)
            .map((line) => line.trim().split(/\s+/))
            .find((parts) => parts.length >= 2 && parts[1] === asset);
        if (!checksumLine) {
            throw new Error(`checksum for ${asset} not found in SHA256SUMS.txt`);
        }
        const expected = checksumLine[0].toLowerCase();

        const archive = await download(`${baseUrl}/${asset}`);
        const actual = crypto.createHash('sha256').update(archive).digest('hex');
        if (actual !== expected) {
            throw new Error(`checksum mismatch for ${asset}`);
        }

        const archivePath = path.join(tmp, asset);
        fs.writeFileSync(archivePath, archive);
        extractArchive(archivePath, tmp, isZip);

        const extracted = path.join(tmp, process.platform === 'win32' ? 'afluid.exe' : 'afluid');
        if (!fs.existsSync(extracted)) {
            throw new Error(`archive did not contain ${path.basename(extracted)}`);
        }

        fs.mkdirSync(VENDOR_DIR, { recursive: true });
        fs.copyFileSync(extracted, dest);
        if (process.platform !== 'win32') {
            fs.chmodSync(dest, 0o755);
        }
        fs.writeFileSync(versionFile, `${tag}\n`);
        return dest;
    } finally {
        fs.rmSync(tmp, { recursive: true, force: true });
    }
}

if (require.main === module) {
    ensureBinary().catch((error) => {
        console.error(`afluid: ${error.message}`);
        process.exit(1);
    });
}

module.exports = { binaryPath, ensureBinary };
