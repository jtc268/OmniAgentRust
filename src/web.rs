use crate::models::{Comment, Session};
use axum::response::Html;

pub fn index(sessions: &[Session]) -> Html<String> {
    let rows = sessions
        .iter()
        .map(|session| {
            format!(
                r#"<tr><td><a href="/sessions/{id}">{title}</a></td><td>{agent}</td><td>{status:?}</td><td>{updated}</td></tr>"#,
                id = escape(&session.id),
                title = escape(&session.title),
                agent = escape(&session.agent_name),
                status = session.status,
                updated = session.updated_at
            )
        })
        .collect::<String>();

    Html(layout(
        "Omnigent RS",
        &format!(
            r#"
<section class="toolbar">
  <form method="post" action="/ui/sessions">
    <input name="title" placeholder="Session title" value="New Rust session" />
    <input name="prompt" placeholder="Initial message" />
    <button type="submit">Create Session</button>
  </form>
</section>
<table>
  <thead><tr><th>Session</th><th>Agent</th><th>Status</th><th>Updated</th></tr></thead>
  <tbody>{rows}</tbody>
</table>
"#
        ),
    ))
}

pub fn session(session: &Session, comments: &[Comment]) -> Html<String> {
    let comments_html = comments
        .iter()
        .map(|comment| {
            format!(
                r#"<article class="message {role:?}"><header>{role:?} · {time}</header><pre>{body}</pre></article>"#,
                role = comment.role,
                time = comment.created_at,
                body = escape(&comment.body)
            )
        })
        .collect::<String>();
    Html(layout(
        &session.title,
        &format!(
            r#"
<p><a href="/">Back to sessions</a></p>
<section class="session-meta">
  <strong>{title}</strong>
  <span>{id}</span>
  <span>{agent}</span>
  <span>{status:?}</span>
</section>
<section class="messages">{comments_html}</section>
<form class="composer" method="post" action="/ui/sessions/{id}/send">
  <textarea name="message" placeholder="Send a message"></textarea>
  <button type="submit">Send</button>
</form>
"#,
            id = escape(&session.id),
            title = escape(&session.title),
            agent = escape(&session.agent_name),
            status = session.status
        ),
    ))
}

pub fn not_found() -> Html<String> {
    Html(layout(
        "Not found",
        r#"<p><a href="/">Back to sessions</a></p>"#,
    ))
}

fn layout(title: &str, body: &str) -> String {
    format!(
        r#"<!doctype html>
<html lang="en">
<head>
  <meta charset="utf-8" />
  <meta name="viewport" content="width=device-width, initial-scale=1" />
  <title>{title}</title>
  <style>
    :root {{
      color-scheme: light dark;
      font-family: ui-sans-serif, system-ui, -apple-system, BlinkMacSystemFont, "Segoe UI", sans-serif;
      background: #f7f7f4;
      color: #20211d;
    }}
    body {{ margin: 0; }}
    header.app {{ background: #102027; color: #fff; padding: 14px 20px; }}
    main {{ max-width: 1080px; margin: 0 auto; padding: 24px 20px 48px; }}
    a {{ color: #0f6b78; }}
    table {{ width: 100%; border-collapse: collapse; background: #fff; border: 1px solid #d8d9d2; }}
    th, td {{ text-align: left; padding: 10px 12px; border-bottom: 1px solid #e5e6df; font-size: 14px; }}
    th {{ background: #edefe7; }}
    input, textarea {{ width: 100%; box-sizing: border-box; border: 1px solid #c7cac1; padding: 10px; font: inherit; }}
    button {{ border: 0; background: #176b5f; color: white; padding: 10px 14px; font: inherit; cursor: pointer; }}
    form {{ display: grid; gap: 10px; }}
    .toolbar {{ margin-bottom: 20px; }}
    .toolbar form {{ grid-template-columns: 1fr 2fr auto; align-items: center; }}
    .session-meta {{ display: flex; gap: 12px; flex-wrap: wrap; align-items: center; margin-bottom: 20px; }}
    .session-meta span {{ background: #edefe7; padding: 4px 8px; border-radius: 4px; }}
    .messages {{ display: grid; gap: 12px; margin-bottom: 20px; }}
    .message {{ background: #fff; border: 1px solid #d8d9d2; padding: 12px; }}
    .message header {{ color: #58605a; font-size: 12px; margin-bottom: 8px; }}
    .message pre {{ white-space: pre-wrap; margin: 0; font: inherit; }}
    .composer textarea {{ min-height: 120px; }}
    @media (max-width: 720px) {{
      .toolbar form {{ grid-template-columns: 1fr; }}
      th:nth-child(4), td:nth-child(4) {{ display: none; }}
    }}
  </style>
</head>
<body>
  <header class="app"><strong>Omnigent RS</strong></header>
  <main>{body}</main>
</body>
</html>"#,
        title = escape(title),
        body = body
    )
}

fn escape(input: &str) -> String {
    input
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}
