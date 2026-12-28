#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
mkdir -p ios/Assets
cp web/mobile.html web/style.css ios/Assets/
cp web/mobile.js ios/Assets/app.js
cd ios
xcodegen generate
xcodebuild -project FreeHands.xcodeproj -scheme FreeHands -sdk iphonesimulator -destination 'generic/platform=iOS Simulator' -derivedDataPath ../target/ios CODE_SIGNING_ALLOWED=NO build
