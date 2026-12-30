---
description: Build Desktop Music Player from source on macOS.
---

# Building On MacOS

### 1. Install prerequisites

Install the following tools:

* [Node.js](https://nodejs.org/)
* [Rust](https://www.rust-lang.org/tools/install)
* [Xcode Command Line Tools](https://developer.apple.com/xcode/resources/)

Install Xcode Command Line Tools using:

```bash
xcode-select --install
```

### 2. Install dependencies

{% tabs %}
{% tab title="npm" %}
```zsh
npm install
```
{% endtab %}

{% tab title="pnpm" %}
```bash
npm install -g pnpm
pnpm install
```
{% endtab %}

{% tab title="Yarn" %}
```zsh
yarn install
```
{% endtab %}
{% endtabs %}

### 3. Run in development mode

{% tabs %}
{% tab title="npm" %}
```bash
npm run tauri dev
```
{% endtab %}

{% tab title="pnpm" %}
```bash
pnpm tauri dev
```
{% endtab %}

{% tab title="Yarn" %}
```bash
yarn tauri dev
```
{% endtab %}
{% endtabs %}

### 4. Build the application

{% tabs %}
{% tab title="npm" %}
```bash
npm run tauri build
```
{% endtab %}

{% tab title="pnpm" %}
```bash
pnpm tauri build
```
{% endtab %}

{% tab title="Yarn" %}
```bash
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
