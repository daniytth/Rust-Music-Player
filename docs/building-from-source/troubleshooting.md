# Troubleshooting

#### Rust or Cargo is not recognized

Restart your terminal after installing Rust. Make sure Cargo is available in your system PATH.

Check the installation:

```bash
rustc --version
cargo --version
```

#### Node.js is not recognized

Check whether Node.js and npm are installed:

```bash
node --version
npm --version
```

#### Dependencies fail to install

Try removing the installed dependencies and reinstalling them using your selected package manager.

#### Tauri build fails

Make sure all platform-specific prerequisites are installed. Check the [official Tauri documentation](https://v2.tauri.app/).
