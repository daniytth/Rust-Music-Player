---
description: Build Desktop Music Player from source on Windows.
---

# Building On Windows

### 1. Install prerequisites

Install the following tools:

* [Node.js](https://nodejs.org/)
* <a href="https://classic.yarnpkg.com/lang/en/docs/install/#windows-stable" target="_blank">Yarn (If You Want To Use It)</a>
* [Rust](https://www.rust-lang.org/tools/install)
* [Microsoft C++ Build Tools](https://visualstudio.microsoft.com/visual-cpp-build-tools/) (When Rust is installed, this comes preinstalled with it.)
* [Microsoft Edge WebView2 Runtime](https://developer.microsoft.com/en-us/microsoft-edge/webview2/) (Should be preinstalled by Windows)

Make sure the C++ build tools include the **Desktop development with C++** workload.

### 2. Install dependencies

Choose your preferred package manager.

{% tabs %}
{% tab title="npm" %}
```powershell
npm install
```
{% endtab %}

{% tab title="pnpm" %}
<pre class="language-powershell"><code class="lang-powershell"><strong>npm install -g pnpm
</strong>pnpm install
</code></pre>
{% endtab %}

{% tab title="Yarn" %}
```powershell
yarn install
```

or

```powershell
yarn
```
{% endtab %}
{% endtabs %}

### 3. Run in development mode

{% tabs %}
{% tab title="npm" %}
```powershell
npm run tauri dev
```
{% endtab %}

{% tab title="pnpm" %}
```powershell
pnpm tauri dev
```
{% endtab %}

{% tab title="Yarn" %}
```powershell
yarn tauri dev
```
{% endtab %}
{% endtabs %}

### 4. Build the application

{% tabs %}
{% tab title="npm" %}
```powershell
npm run tauri -- build
```
{% endtab %}

{% tab title="pnpm" %}
```powershell
pnpm tauri build
```
{% endtab %}

{% tab title="Yarn" %}
```powershell
yarn tauri build
```
{% endtab %}
{% endtabs %}

Build artifacts are generated inside:

```
src-tauri/target/release/bundle/
```

## Optional Dependencies

Some features may require additional external tools or API credentials.

| Dependency          | Purpose                             |
| ------------------- | ----------------------------------- |
| yt-dlp              | YouTube and YouTube Music downloads |
| FFmpeg              | Audio processing and conversion     |
| YouTube Data API v3 | YouTube search functionality        |

See the [yt-dlp documentation](https://github.com/yt-dlp/yt-dlp) for installation instructions.
