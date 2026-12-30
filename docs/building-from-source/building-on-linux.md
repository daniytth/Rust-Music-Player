---
description: Build Desktop Music Player from source on Linux.
---

# Building On Linux

### 1. Install prerequisites

Install Rust, Node.js, and the required system libraries.

#### Ubuntu / Debian

```bash
sudo apt update

sudo apt install -y \
  build-essential \
  curl \
  wget \
  file \
  libssl-dev \
  libayatana-appindicator3-dev \
  librsvg2-dev \
  libwebkit2gtk-4.1-dev \
  patchelf
```

Install [Node.js](https://nodejs.org/) and [Rust](https://www.rust-lang.org/tools/install) if they are not already available.

{% hint style="info" %}
Other Linux distributions may require different package names. Check the [Tauri Linux prerequisites](https://v2.tauri.app/start/prerequisites/#linux).
{% endhint %}

### 2. Install dependencies

{% tabs %}
{% tab title="npm" %}
```bash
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
```bash
yarn install
```

or

```bash
yarn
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
