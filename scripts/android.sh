#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
sdk="${ANDROID_HOME:?Define ANDROID_HOME}"
bt="${BUILD_TOOLS:-$sdk/build-tools/35.0.0}"
jar="$sdk/platforms/android-35/android.jar"
out="$PWD/target/apk"
mkdir -p "$out"/{classes,assets,dex} dist
zx="$out/core-3.5.3.jar"
if [[ ! -f "$zx" ]]; then curl -fsSL https://repo.maven.apache.org/maven2/com/google/zxing/core/3.5.3/core-3.5.3.jar -o "$zx"; fi
echo "8d8064c1636fdaef7189dd9055c7d59950a8940a12f2293956446ec3c109fd82  $zx" | sha256sum -c -
cp web/mobile.html web/style.css "$out/assets/"
cp web/mobile.js "$out/assets/app.js"
javac -encoding UTF-8 -source 8 -target 8 -cp "$jar:$zx" -d "$out/classes" android/src/app/freehands/*.java
"$bt/d8" --release --lib "$jar" --min-api 26 --output "$out/dex" "$zx" "$out/classes/app/freehands/"*.class
"$bt/aapt2" link -I "$jar" --manifest android/AndroidManifest.xml -A "$out/assets" -o "$out/app.apk"
(cd "$out/dex" && zip -q "$out/app.apk" classes.dex)
"$bt/zipalign" -f 4 "$out/app.apk" "$out/aligned.apk"
key="${ANDROID_KEYSTORE:-$out/beta.jks}"
if [[ ! -f "$key" && -z "${ANDROID_KEYSTORE:-}" ]]; then
 keytool -genkeypair -keystore "$key" -storepass android -keypass android -alias beta -keyalg RSA -keysize 3072 -dname "CN=FreeHands Local Test" -validity 365
fi
export FH_STORE_PASS="${FH_STORE_PASS:-android}"
"$bt/apksigner" sign --ks "$key" --ks-pass env:FH_STORE_PASS --out dist/FreeHands-android.apk "$out/aligned.apk"
"$bt/apksigner" verify --verbose dist/FreeHands-android.apk
