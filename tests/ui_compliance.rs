/// Integration test suite for the Machina-Watch Web UI.
/// Verifies structural and branding compliance without requiring a running server.
/// These tests parse the raw HTML served by `serve_ui()` and assert:
///
/// 1. Canonical Ubuntu branding rules (color palette, font, header)
/// 2. Dual-panel layout (single chat panel on left, sidebar on right)
/// 3. Key interactive elements are present and correctly identified
/// 4. Settings modal is hidden by default (not a persistent layout element)
///
/// Run with: cargo test --test ui_compliance

// Helper: extract HTML body from the axum response
async fn get_ui_html() -> String {
    use axum::response::IntoResponse;
    use machina_watch::web_ui::serve_ui;
    let resp: axum::response::Response = serve_ui().await.into_response();
    let body = axum::body::to_bytes(resp.into_body(), usize::MAX)
        .await
        .expect("Failed to read UI body");
    String::from_utf8(body.to_vec()).expect("UI is not valid UTF-8")
}

// ─────────────────────────────────────────────────────────────
// SECTION 1: Canonical Branding
// ─────────────────────────────────────────────────────────────

#[tokio::test]
async fn test_canonical_ubuntu_orange_is_defined() {
    let html = get_ui_html().await;
    assert!(
        html.contains("--ubuntu-orange: #E95420"),
        "CSS variable --ubuntu-orange must be set to #E95420 (Ubuntu Orange)"
    );
}

#[tokio::test]
async fn test_canonical_orange_is_not_aubergine() {
    let html = get_ui_html().await;
    // Aubergine colors should NOT be present (per user requirement)
    assert!(
        !html.contains("#77216F"),
        "Canonical Aubergine #77216F must not be used in the UI"
    );
    assert!(
        !html.contains("#5E2750"),
        "Canonical Aubergine #5E2750 must not be used in the UI"
    );
}

#[tokio::test]
async fn test_canonical_dark_header_background() {
    let html = get_ui_html().await;
    // The header must use the dark neutral (not white or aubergine)
    assert!(
        html.contains("--neutral-dark: #333333"),
        "Header neutral dark color must be #333333"
    );
}

#[tokio::test]
async fn test_ubuntu_font_is_loaded() {
    let html = get_ui_html().await;
    assert!(
        html.contains("fonts.googleapis.com") && html.contains("Ubuntu"),
        "The Ubuntu font must be loaded via Google Fonts"
    );
}

#[tokio::test]
async fn test_logo_uses_canonical_branding() {
    let html = get_ui_html().await;
    // Logo should contain "MACHINA" and the bold "WATCH"
    assert!(
        html.contains("MACHINA<b>WATCH</b>"),
        "Header logo must read 'MACHINA<b>WATCH</b>'"
    );
}

// ─────────────────────────────────────────────────────────────
// SECTION 2: Layout Structure
// ─────────────────────────────────────────────────────────────

#[tokio::test]
async fn test_single_main_layout_container() {
    let html = get_ui_html().await;
    // There must be exactly one <main> element
    let count = html.matches("<main>").count();
    assert_eq!(count, 1, "There must be exactly one <main> element (found {})", count);
}

#[tokio::test]
async fn test_single_chat_panel_exists() {
    let html = get_ui_html().await;
    let count = html.matches("class=\"chat-panel\"").count();
    assert_eq!(count, 1, "There must be exactly ONE chat-panel div (found {})", count);
}

#[tokio::test]
async fn test_single_right_sidebar_exists() {
    let html = get_ui_html().await;
    let count = html.matches("class=\"right-sidebar\"").count();
    assert_eq!(count, 1, "There must be exactly ONE right-sidebar div (found {})", count);
}

#[tokio::test]
async fn test_chat_panel_before_sidebar_in_dom() {
    let html = get_ui_html().await;
    let chat_pos = html.find("class=\"chat-panel\"").expect("chat-panel not found");
    let sidebar_pos = html.find("class=\"right-sidebar\"").expect("right-sidebar not found");
    assert!(
        chat_pos < sidebar_pos,
        "The chat-panel must appear before the right-sidebar in the DOM (left-to-right layout)"
    );
}

#[tokio::test]
async fn test_no_duplicate_provider_belt() {
    let html = get_ui_html().await;
    let count = html.matches("id=\"provider-belt\"").count();
    assert_eq!(count, 1, "There must be exactly one #provider-belt (found {})", count);
}

#[tokio::test]
async fn test_no_duplicate_chat_area() {
    let html = get_ui_html().await;
    let count = html.matches("id=\"chat-area\"").count();
    assert_eq!(count, 1, "There must be exactly one #chat-area (found {})", count);
}

#[tokio::test]
async fn test_no_duplicate_input_container() {
    let html = get_ui_html().await;
    let count = html.matches("id=\"input-container\"").count();
    assert_eq!(count, 1, "There must be exactly one #input-container (found {})", count);
}

// ─────────────────────────────────────────────────────────────
// SECTION 3: Sidebar Panels
// ─────────────────────────────────────────────────────────────

#[tokio::test]
async fn test_insights_panel_present() {
    let html = get_ui_html().await;
    assert!(
        html.contains("id=\"insights-list\""),
        "The #insights-list panel must be present on the right sidebar"
    );
}

#[tokio::test]
async fn test_disk_charts_panel_present() {
    let html = get_ui_html().await;
    assert!(
        html.contains("id=\"disk-charts\""),
        "The #disk-charts panel must be present on the right sidebar"
    );
}

#[tokio::test]
async fn test_insights_panel_inside_sidebar() {
    let html = get_ui_html().await;
    let sidebar_pos = html.find("class=\"right-sidebar\"").expect("right-sidebar not found");
    let insights_pos = html.find("id=\"insights-list\"").expect("insights-list not found");
    assert!(
        insights_pos > sidebar_pos,
        "#insights-list must be inside the .right-sidebar"
    );
}

#[tokio::test]
async fn test_disk_charts_inside_sidebar() {
    let html = get_ui_html().await;
    let sidebar_pos = html.find("class=\"right-sidebar\"").expect("right-sidebar not found");
    let disk_pos = html.find("id=\"disk-charts\"").expect("disk-charts not found");
    assert!(
        disk_pos > sidebar_pos,
        "#disk-charts must be inside the .right-sidebar"
    );
}

// ─────────────────────────────────────────────────────────────
// SECTION 4: Settings Modal
// ─────────────────────────────────────────────────────────────

#[tokio::test]
async fn test_settings_modal_is_hidden_by_default() {
    let html = get_ui_html().await;
    // The overlay must use display:none (not flex) by default
    // The CSS rule must define it as hidden
    assert!(
        html.contains("#settings-overlay { display: none;"),
        "Settings overlay must be hidden (display: none) by default"
    );
}

#[tokio::test]
async fn test_settings_toggle_button_in_header() {
    let html = get_ui_html().await;
    // The gear icon button must be inside the <header>
    let header_start = html.find("<header>").expect("header element not found");
    let header_end = html.find("</header>").expect("closing header tag not found");
    let header_html = &html[header_start..header_end];
    assert!(
        header_html.contains("toggleSettings()"),
        "The settings toggle button must be inside the <header>"
    );
}

#[tokio::test]
async fn test_settings_modal_not_in_main_flow() {
    let html = get_ui_html().await;
    // The settings overlay must NOT be placed inside <main>
    let main_start = html.find("<main>").expect("main element not found");
    let main_end = html.find("</main>").expect("closing main tag not found");
    let in_main = &html[main_start..main_end];
    assert!(
        !in_main.contains("id=\"settings-overlay\""),
        "Settings modal must NOT be inside the <main> layout flow"
    );
}

// ─────────────────────────────────────────────────────────────
// SECTION 5: Key Interactive Elements
// ─────────────────────────────────────────────────────────────

#[tokio::test]
async fn test_input_box_present() {
    let html = get_ui_html().await;
    assert!(
        html.contains("id=\"input-box\""),
        "The chat input field #input-box must be present"
    );
}

#[tokio::test]
async fn test_send_button_present() {
    let html = get_ui_html().await;
    assert!(
        html.contains("class=\"send-btn\""),
        "The send button with class .send-btn must be present"
    );
}

#[tokio::test]
async fn test_quick_action_chips_present() {
    let html = get_ui_html().await;
    assert!(
        html.contains("class=\"action-chip\""),
        "Quick action chips with class .action-chip must be present"
    );
}

#[tokio::test]
async fn test_uptime_display_in_header() {
    let html = get_ui_html().await;
    let header_start = html.find("<header>").expect("header element not found");
    let header_end = html.find("</header>").expect("closing header tag not found");
    let header_html = &html[header_start..header_end];
    assert!(
        header_html.contains("id=\"uptime-display\""),
        "The uptime display must be in the header"
    );
}

// ─────────────────────────────────────────────────────────────
// SECTION 6: CSS Layout Rules
// ─────────────────────────────────────────────────────────────

#[tokio::test]
async fn test_body_is_column_flex() {
    let html = get_ui_html().await;
    assert!(
        html.contains("display: flex") && html.contains("flex-direction: column"),
        "Body must use column flexbox layout"
    );
}

#[tokio::test]
async fn test_main_is_row_flex() {
    let html = get_ui_html().await;
    // main { display: flex; } with default row direction (no flex-direction: column)
    // We check for the correct main flex layout
    assert!(
        html.contains("main {") && html.contains("display: flex;"),
        "The <main> element must use flexbox display"
    );
}

#[tokio::test]
async fn test_chat_panel_grows_to_fill() {
    let html = get_ui_html().await;
    assert!(
        html.contains(".chat-panel {") && html.contains("flex-grow: 1"),
        ".chat-panel must use flex-grow: 1 to occupy remaining horizontal space"
    );
}

#[tokio::test]
async fn test_sidebar_has_fixed_width() {
    let html = get_ui_html().await;
    // Sidebar must have a fixed width, not be fluid
    assert!(
        html.contains(".right-sidebar {") && html.contains("width: 350px"),
        ".right-sidebar must have a fixed width of 350px"
    );
}
