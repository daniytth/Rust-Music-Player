import { Component, type ErrorInfo, type ReactNode } from "react";

interface Props {
  children: ReactNode;
}

interface State {
  error: Error | null;
  errorInfo: ErrorInfo | null;
}

export class ErrorBoundary extends Component<Props, State> {
  state: State = { error: null, errorInfo: null };

  static getDerivedStateFromError(error: Error): Partial<State> {
    return { error };
  }

  componentDidCatch(error: Error, errorInfo: ErrorInfo) {
    console.error("[ErrorBoundary] React error:", error, errorInfo);
    this.setState({ error, errorInfo });
  }

  render() {
    if (this.state.error) {
      const err = this.state.error;
      const name = err.name ?? "(no name)";
      const message = err.message ?? "(no message)";
      const stack = err.stack ?? "(no stack)";
      const componentStack =
        this.state.errorInfo?.componentStack ?? "(no component stack)";
      const route = window.location.pathname || "/";
      const userAgent = navigator.userAgent;

      const copyText = [
        `Route: ${route}`,
        `User-Agent: ${userAgent}`,
        `Error name: ${name}`,
        `Error message: ${message}`,
        "",
        "--- Stack ---",
        stack,
        "",
        "--- Component stack ---",
        componentStack,
      ].join("\n");

      return (
        <div
          style={{
            padding: 32,
            height: "100vh",
            display: "flex",
            flexDirection: "column",
            justifyContent: "center",
            alignItems: "center",
            fontFamily: "system-ui, sans-serif",
            background: "#141218",
            color: "#E6E0E9",
            gap: 16,
            overflow: "auto",
          }}
        >
          <h1 style={{ margin: 0, fontSize: 24 }}>Something went wrong</h1>
          <p
            style={{
              margin: 0,
              opacity: 0.8,
              maxWidth: 480,
              textAlign: "center",
            }}
          >
            The app hit an unexpected error. Copy the details below to help
            diagnose.
          </p>
          <div style={{ fontSize: 13, opacity: 0.9 }}>
            Route:{" "}
            <code
              style={{
                background: "#49454F",
                padding: "2px 6px",
                borderRadius: 4,
              }}
            >
              {route}
            </code>
          </div>
          <pre
            style={{
              background: "#49454F",
              color: "#E6E0E9",
              padding: 16,
              borderRadius: 8,
              maxWidth: 900,
              maxHeight: 340,
              overflow: "auto",
              fontSize: 12,
              whiteSpace: "pre-wrap",
              wordBreak: "break-word",
              userSelect: "text",
            }}
          >
            {copyText}
          </pre>
          <div style={{ display: "flex", gap: 8 }}>
            <button
              onClick={() => {
                try {
                  navigator.clipboard.writeText(copyText);
                } catch {
                  /* clipboard may not be available */
                }
              }}
              style={{
                padding: "10px 20px",
                borderRadius: 8,
                border: "1px solid #938F99",
                background: "transparent",
                color: "#E6E0E9",
                cursor: "pointer",
                fontWeight: 500,
              }}
            >
              Copy details
            </button>
            <button
              onClick={() => window.location.reload()}
              style={{
                padding: "10px 20px",
                borderRadius: 8,
                border: "none",
                background: "#D0BCFF",
                color: "#381E72",
                cursor: "pointer",
                fontWeight: 500,
              }}
            >
              Reload
            </button>
          </div>
        </div>
      );
    }
    return this.props.children;
  }
}
