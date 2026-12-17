#!/bin/sh
set -eu
mkdir -p dist
cd packages/vscode-extension
../../node_modules/.bin/esbuild extension.js --bundle --platform=node --target=node20 --external:vscode --outfile=main.js
cp ../../LICENSE .
../../node_modules/.bin/vsce package --no-dependencies --allow-missing-repository --out ../../dist/shallnotexec.vsix
