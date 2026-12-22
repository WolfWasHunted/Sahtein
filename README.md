# Sahtein

Turn cooking videos from TikTok, Instagram and YouTube into written recipes. Free, no account, no servers. Everything runs on the phone.

Built with Rust (engine) and Tauri 2 (Android + iOS shell), with a small plain HTML/CSS/JS interface.

## How it works

Paste or share a link. Sahtein tries these in order and stops at the first that yields a recipe:

1. **Structured recipe data** on the page (food blogs, some video sites).
2. **The post's description / caption**, parsed into ingredients and steps. Handles English, Arabic (including Arabic digits and Lebanese wording such as "بدنا" and "طريقة العمل") and French. Also reads the TikTok, Instagram and YouTube page data.
3. **The video's audio**, if the description has no recipe. The video is downloaded, the audio decoded in Rust, and transcribed **on the phone** with Whisper (whisper.cpp). The transcript is then turned into ingredients and steps. Recipes made this way are marked "Check me".
4. If the site won't hand over the video, the user can **pick a saved video** from their phone, or **paste text**.

The speech model is downloaded once from inside the app (60 MB "Standard" or 190 MB "Better") so the app install stays small.

## Layout

```
core/        Rust engine: fetching, parsing, audio decoding, Whisper, pipeline (24 tests)
src-tauri/   Tauri app: commands, local storage, config, icons
ui/          The interface (no build step)
```

## Run the engine tests (any computer with Rust)

```
cd core
cargo test
```

## Build for Android

You need: Rust, Node 18+, JDK 17, Android Studio (SDK + NDK), and CMake (for Whisper).

```
rustup target add aarch64-linux-android armv7-linux-androideabi i686-linux-android x86_64-linux-android
cargo install tauri-cli --version "^2" --locked
cd sahtein
cargo tauri android init
cargo tauri android dev            # run on a connected phone/emulator
cargo tauri android build --apk    # release APK
```

Set `ANDROID_HOME`, `NDK_HOME` and `JAVA_HOME` first. If Whisper fails to compile for Android, build once without it (`--no-default-features`) to confirm the rest works, then fix the NDK/CMake setup.

## Let GitHub build the Android APK (no Android Studio needed)

1. Put the project in a GitHub repo (the `.github/workflows/android.yml` file is what triggers the build).
2. Open the repo's **Actions** tab, choose **Build Android APK**, click **Run workflow**. It also runs on every push.
3. Wait 20-40 minutes the first time (later builds are faster). When it turns green, open the run and download **Sahtein-apk** at the bottom. Unzip it to get `Sahtein.apk`.
4. Send the APK to your phone, tap it, and allow "install unknown apps" when asked.

If the speech engine fails to compile for Android, the workflow automatically builds again without it and says so in the run summary.
The APK is signed with a development key stored in `signing/`. That is fine for installing on your own phone and lets new versions update over old ones. Keep the repo private, and don't publish to the Play Store with this key.

## Build for iOS (needs a Mac with Xcode)

```
rustup target add aarch64-apple-ios aarch64-apple-ios-sim
cargo tauri ios init
cargo tauri ios dev                # simulator or connected iPhone
cargo tauri ios build
```

Installing on your own iPhone is free with a personal Apple ID (the app expires after 7 days and needs re-installing). A permanent App Store release needs the paid Apple Developer program ($99/year). Android has no such cost for sideloading.

## Getting links into the app

**Works everywhere, nothing to set up:** copy the link in TikTok/Instagram/YouTube, open Sahtein, tap **Add recipe**. The link in your clipboard is offered with one tap.

**Android share sheet (optional, not tested yet):** so "Share → Sahtein" works. After `cargo tauri android init`, edit the generated files under `src-tauri/gen/android/app/src/main/`:

1. In `AndroidManifest.xml`, inside the main `<activity>` element, add:
   ```xml
   <intent-filter>
     <action android:name="android.intent.action.SEND" />
     <category android:name="android.intent.category.DEFAULT" />
     <data android:mimeType="text/plain" />
   </intent-filter>
   ```
2. In `MainActivity.kt`, forward the shared text to the page. The UI already exposes `window.__sahteinShare(text)`:
   ```kotlin
   class MainActivity : TauriActivity() {
     private var web: android.webkit.WebView? = null
     override fun onWebViewCreate(webView: android.webkit.WebView) {
       web = webView
       handle(intent)
     }
     override fun onNewIntent(intent: android.content.Intent) {
       super.onNewIntent(intent)
       handle(intent)
     }
     private fun handle(i: android.content.Intent?) {
       if (i?.action != android.content.Intent.ACTION_SEND) return
       val t = i.getStringExtra(android.content.Intent.EXTRA_TEXT) ?: return
       val js = "window.__sahteinShare(" + org.json.JSONObject.quote(t) + ")"
       web?.post { web?.evaluateJavascript(js, null) }
     }
   }
   ```
   The exact hook name can differ between Tauri versions. If `onWebViewCreate` doesn't exist in yours, tell me the error and I'll adjust it.

**iOS share sheet** needs a separate Share Extension target in Xcode. It's a bigger job, so the clipboard flow is the iOS path for now.

## Known limits

- The Tauri layer (`src-tauri`) and the Android/iOS builds have **not been compiled yet**. They were written against the Tauri 2.13 source, and the engine itself is tested. Expect to fix a few small errors on the first build.
- Instagram and TikTok change their pages often and sometimes block non-browser requests. When that happens the app falls back to "pick a saved video" or "paste text" instead of failing silently.
- YouTube audio only works when the page exposes a plain stream URL. Many videos won't, but their descriptions usually contain the recipe.
- Speech recognition of Arabic dialects is imperfect, so use the "Better" model and check the result. Videos are capped at 10 minutes of audio.
- The Whisper model download needs internet once. After that, audio recipes work offline from a saved video.
