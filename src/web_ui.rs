use axum::response::{Html, IntoResponse};

/// Serves the single-page web interface for Machina-Watch.
/// The interface follows Canonical (Ubuntu) design guidelines:
/// - Palette: Ubuntu Orange (#E95420), Aubergine (#772953), and Canonical Grey (#AEA79F).
/// - Typography: Ubuntu Font Family.
pub async fn serve_ui() -> impl IntoResponse {
    Html(r#"<!DOCTYPE html>
<html lang="en">
<head>
    <meta charset="UTF-8">
    <meta name="viewport" content="width=device-width, initial-scale=1.0">
    <title>Machina-Watch | Ubuntu Edition</title>
    <link href="https://fonts.googleapis.com/css2?family=Ubuntu:wght@300;400;500;700&display=swap" rel="stylesheet">
    <style>
        :root {
            --ubuntu-orange: #E95420;
            --neutral-dark: #333333;
            --neutral-mid: #5E5E5E;
            --warm-grey: #F7F7F7;
            --sidebar-bg: #FFFFFF;
            --text-dark: #333333;
            --text-light: #666666;
            --border-color: #D9D9D9;
            --success-color: #0E8420;
            --error-color: #C7162B;
            --warning-color: #F99B11;
            --thinking-color: #F99B11;
            --telegram-color: #0088cc;
        }
        
        * { box-sizing: border-box; }
        body {
            background-color: var(--warm-grey);
            color: var(--text-dark);
            font-family: 'Ubuntu', -apple-system, sans-serif;
            margin: 0;
            padding: 0;
            display: flex;
            flex-direction: column;
            height: 100vh;
            overflow: hidden;
        }

        /* Layout */
        main {
            display: flex;
            flex-grow: 1;
            overflow: hidden;
        }

        .chat-panel {
            flex-grow: 1;
            display: flex;
            flex-direction: column;
            background: var(--warm-grey);
            border-right: 1px solid var(--border-color);
        }

        .right-sidebar {
            width: 350px;
            display: flex;
            flex-direction: column;
            background: var(--sidebar-bg);
            box-shadow: -2px 0 10px rgba(0,0,0,0.02);
            z-index: 50;
            overflow-y: auto;
        }

        /* Sidebar Panels */
        .sidebar-section {
            padding: 20px;
            display: flex;
            flex-direction: column;
            border-bottom: 1px solid var(--border-color);
            flex-shrink: 0;
        }
        .sidebar-section:last-child { border-bottom: none; }
        .sidebar-section h3 {
            margin: 0 0 16px 0;
            font-size: 0.8rem;
            text-transform: uppercase;
            letter-spacing: 1px;
            color: var(--text-light);
            display: flex;
            justify-content: space-between;
            align-items: center;
        }
        .section-icon { color: var(--ubuntu-orange); }

        /* Insights Feed */
        #insights-list {
            display: flex;
            flex-direction: column;
            gap: 12px;
        }
        .insight-card {
            padding: 12px;
            border-radius: 4px;
            background: #fdfdfd;
            border: 1px solid #EEE;
            border-left: 4px solid var(--text-light);
            transition: transform 0.2s;
        }
        .insight-card:hover { transform: translateX(2px); }
        .insight-card.severity-Critical { border-left-color: var(--error-color); background: rgba(199, 22, 43, 0.02); }
        .insight-card.severity-Warning { border-left-color: var(--warning-color); background: rgba(249, 155, 17, 0.02); }
        .insight-card.severity-Info { border-left-color: var(--success-color); }
        .insight-card .category { font-size: 0.65rem; font-weight: 700; text-transform: uppercase; color: var(--text-light); margin-bottom: 2px; }
        .insight-card .summary { font-size: 0.8rem; font-weight: 500; margin-bottom: 4px; }
        .insight-card .action { font-size: 0.7rem; color: var(--text-light); font-style: italic; }

        /* Disk Charts */
        #disk-charts {
            display: flex;
            flex-direction: column;
            gap: 12px;
        }
        .disk-meter {
            display: flex;
            align-items: center;
            gap: 16px;
        }
        .pie-container { position: relative; width: 40px; height: 40px; flex-shrink: 0; }
        .disk-info { flex-grow: 1; overflow: hidden; min-width: 0; }
        .disk-info .mount { font-size: 0.75rem; font-weight: 700; color: var(--text-dark); word-break: break-all; line-height: 1.2; margin-bottom: 2px; }
        .disk-info .stats { font-size: 0.65rem; color: var(--text-light); }
        
        svg.pie-chart { transform: rotate(-90deg); overflow: visible; }
        circle.bg   { fill: none; stroke: #E5E5E5; stroke-width: 4; }
        circle.used { fill: none; stroke: var(--ubuntu-orange); stroke-width: 4; stroke-linecap: round; transition: stroke-dasharray 0.4s ease; }
        circle.used.warning  { stroke: var(--warning-color); }
        circle.used.critical { stroke: var(--error-color); }

        /* Canonical Header */
        header {
            background-color: var(--neutral-dark);
            color: white;
            padding: 8px 16px;
            display: flex;
            justify-content: space-between;
            align-items: center;
            box-shadow: 0 2px 4px rgba(0,0,0,0.1);
            z-index: 100;
        }
        .header-stats {
            display: flex;
            align-items: center;
            gap: 15px;
        }
        .status-badge {
            display: flex;
            align-items: center;
            gap: 6px;
            font-size: 0.75rem;
            padding: 2px 8px;
            border-radius: 12px;
            background: rgba(255,255,255,0.1);
        }
        .dot { width: 8px; height: 8px; border-radius: 50%; }
        .dot.active { background: #4CAF50; box-shadow: 0 0 5px #4CAF50; }
        .dot.inactive { background: var(--error-color); }
        .logo {
            font-weight: 300;
            font-size: 1.5rem;
            display: flex;
            align-items: center;
            gap: 8px;
        }
        .logo b { font-weight: 700; color: var(--ubuntu-orange); }

        /* Provider Chain Display */
        #provider-belt {
            background: white;
            border-bottom: 1px solid var(--border-color);
            padding: 12px 24px;
            display: flex;
            align-items: center;
            gap: 12px;
            overflow-x: auto;
        }
        .belt-label {
            font-size: 0.8rem;
            font-weight: 700;
            color: var(--text-light);
            text-transform: uppercase;
            letter-spacing: 0.5px;
            white-space: nowrap;
        }
        .provider-pill {
            padding: 4px 12px;
            border-radius: 20px;
            font-size: 0.85rem;
            font-weight: 500;
            background-color: #EEEEEE;
            border: 1px solid var(--border-color);
            color: var(--text-light);
            transition: all 0.3s ease;
            display: flex;
            align-items: center;
            gap: 6px;
            white-space: nowrap;
        }
        .pill-active { background-color: var(--ubuntu-orange); color: white; border-color: var(--ubuntu-orange); }
        
        /* Provider States */
        .state-thinking { animation: pulseOrange 1.5s infinite; color: white !important; }
        .state-success { background-color: var(--success-color); color: white; border-color: var(--success-color); }
        .state-error { background-color: var(--error-color); color: white; border-color: var(--error-color); }
        
        @keyframes pulseOrange {
            0% { background-color: var(--thinking-color); box-shadow: 0 0 0 0 rgba(249, 155, 17, 0.4); }
            70% { background-color: var(--ubuntu-orange); box-shadow: 0 0 0 8px rgba(249, 155, 17, 0); }
            100% { background-color: var(--thinking-color); box-shadow: 0 0 0 0 rgba(249, 155, 17, 0); }
        }

        #chat-area {
            flex-grow: 1;
            padding: 30px;
            overflow-y: auto;
            display: flex;
            flex-direction: column;
            gap: 20px;
        }

        #chat-area::-webkit-scrollbar { width: 10px; }
        #chat-area::-webkit-scrollbar-track { background: var(--warm-grey); }
        #chat-area::-webkit-scrollbar-thumb { background: #CCC; border-radius: 5px; border: 2px solid var(--warm-grey); }

        .message {
            max-width: 85%;
            padding: 16px 20px;
            border-radius: 8px;
            line-height: 1.6;
            font-size: 1rem;
            position: relative;
            box-shadow: 0 1px 3px rgba(0,0,0,0.05);
            animation: slideIn 0.3s ease-out;
            white-space: pre-wrap;
        }
        @keyframes slideIn { from { opacity: 0; transform: translateY(15px); } to { opacity: 1; transform: translateY(0); } }

        .user-msg {
            align-self: flex-end;
            background-color: var(--neutral-dark);
            color: white;
            border-bottom-right-radius: 0;
        }
        .system-msg {
            align-self: flex-start;
            background-color: white;
            color: var(--text-dark);
            border: 1px solid var(--border-color);
            border-bottom-left-radius: 0;
        }

        .sys-source {
            font-size: 0.75rem;
            color: var(--ubuntu-orange);
            font-weight: 700;
            margin-top: 10px;
            display: block;
            border-top: 1px solid #EEE;
            padding-top: 8px;
        }

        #input-container {
            background-color: white;
            border-top: 1px solid var(--border-color);
            padding: 24px 32px;
        }
        .input-box-wrapper {
            max-width: 1000px;
            margin: 0 auto;
            position: relative;
            display: flex;
            gap: 12px;
        }
        #input-box {
            flex-grow: 1;
            padding: 12px 18px;
            border: 1px solid var(--border-color);
            border-radius: 4px;
            font-family: inherit;
            font-size: 1.05rem;
            outline: none;
            transition: border-color 0.2s;
        }
        #input-box:focus { border-color: var(--ubuntu-orange); box-shadow: 0 0 0 2px rgba(233, 84, 32, 0.1); }
        
        .send-btn {
            background-color: var(--ubuntu-orange);
            color: white;
            border: none;
            padding: 0 24px;
            border-radius: 4px;
            font-weight: 700;
            cursor: pointer;
            transition: background 0.2s;
        }
        .send-btn:hover { background-color: #D34615; }

        .quick-actions {
            display: flex;
            gap: 10px;
            margin-top: 12px;
            justify-content: center;
        }
        .action-chip {
            background: transparent;
            border: 1px solid var(--ubuntu-orange);
            color: var(--ubuntu-orange);
            padding: 4px 12px;
            border-radius: 4px;
            font-size: 0.85rem;
            cursor: pointer;
            transition: all 0.2s;
        }
        .action-chip:hover { background: var(--ubuntu-orange); color: white; }

        #spinner-overlay {
            display: none;
            align-items: center;
            gap: 12px;
            color: var(--text-light);
            font-size: 0.9rem;
            margin-top: 8px;
        }

        /* Settings Modal Styles */
        .settings-toggle { background: transparent; border: none; cursor: pointer; padding: 4px; display: flex; opacity: 0.8; transition: opacity 0.2s; }
        .settings-toggle:hover { opacity: 1; }
        
        #settings-overlay { display: none; position: fixed; top: 0; left: 0; width: 100%; height: 100%; background: rgba(0,0,0,0.5); z-index: 1000; align-items: center; justify-content: center; backdrop-filter: blur(2px); }
        .modal { background: white; width: 90%; max-width: 650px; border-radius: 4px; box-shadow: 0 10px 40px rgba(0,0,0,0.3); display: flex; flex-direction: column; max-height: 90vh; }
        .modal-header { padding: 16px 24px; border-bottom: 1px solid var(--border-color); display: flex; justify-content: space-between; align-items: center; }
        .modal-header h3 { margin: 0; font-weight: 400; color: var(--ubuntu-orange); }
        .close-btn { font-size: 1.5rem; background: none; border: none; cursor: pointer; color: var(--text-light); }
        
        #settings-form-content { padding: 24px; overflow-y: auto; }
        .setting-section { margin-bottom: 24px; }
        .setting-section h4 { color: var(--ubuntu-orange); font-size: 0.9rem; border-bottom: 1px solid #EEE; padding-bottom: 8px; margin-bottom: 16px; text-transform: uppercase; }
        
        .form-group { margin-bottom: 16px; display: flex; flex-direction: column; gap: 6px; }
        .form-group label { font-size: 0.85rem; font-weight: 500; color: var(--text-dark); }
        .form-group input[type="text"], .form-group input[type="number"], .form-group select { padding: 8px 12px; border: 1px solid var(--border-color); border-radius: 4px; font-family: inherit; }
        .form-row { display: grid; grid-template-columns: 1fr 1fr; gap: 16px; }
        
        .checkbox-group { display: flex; align-items: center; gap: 10px; margin-bottom: 12px; }
        .checkbox-group input { width: 18px; height: 18px; accent-color: var(--ubuntu-orange); }
        
        .modal-footer { padding: 16px 24px; border-top: 1px solid var(--border-color); display: flex; justify-content: flex-end; gap: 12px; }
        .btn-cancel { padding: 10px 20px; border: 1px solid var(--border-color); background: white; border-radius: 4px; cursor: pointer; }
        .btn-save { padding: 10px 20px; border: none; background: var(--ubuntu-orange); color: white; font-weight: 700; border-radius: 4px; cursor: pointer; }
        
        .channel-tag { 
            position: absolute; 
            top: -10px; 
            right: 8px; 
            font-size: 0.55rem; 
            background: #f1f1f1; 
            padding: 1px 6px; 
            border-radius: 8px; 
            color: #777;
            border: 1px solid #ddd;
            z-index: 10;
            font-weight: 700;
            text-transform: uppercase;
            box-shadow: 0 1px 2px rgba(0,0,0,0.05);
        }
        .user-msg .channel-tag { right: auto; left: 8px; }
        .message { position: relative; }
        .has-tag { padding-top: 18px !important; }
    </style>
</head>
<body>
    <header>
        <div class="logo">MACHINA<b>WATCH</b></div>
        <div class="header-stats">
            <div id="tg-header-status" class="status-badge" style="display:none;">
                <div class="dot" id="tg-dot"></div>
                <span>TG BOT</span>
            </div>
            <div id="uptime-display" style="font-size: 0.8rem; font-weight: 300;">Uptime: ...</div>
            <button class="settings-toggle" onclick="toggleSettings()" title="Settings">
                <svg width="20" height="20" viewBox="0 0 24 24" fill="white"><path d="M19.14,12.94c0.04-0.3,0.06-0.61,0.06-0.94c0-0.32-0.02-0.64-0.07-0.94l2.03-1.58c0.18-0.14,0.23-0.41,0.12-0.61 l-1.92-3.32c-0.12-0.22-0.37-0.29-0.59-0.22l-2.39,0.96c-0.5-0.38-1.03-0.7-1.62-0.94L14.4,2.81c-0.04-0.24-0.24-0.41-0.48-0.41 h-3.84c-0.24,0-0.43,0.17-0.47,0.41l-0.36,2.54c-0.59,0.24-1.13,0.57-1.62,0.94l-2.39-0.96c-0.22-0.08-0.47,0-0.59,0.22L2.74,8.87 C2.62,9.08,2.66,9.34,2.86,9.48l2.03,1.58C4.84,11.36,4.81,11.69,4.81,12c0,0.31,0.02,0.65,0.07,0.94l-2.03,1.58 c-0.18,0.14-0.23,0.41-0.12,0.61l1.92,3.32c0.12,0.22,0.37,0.29,0.59,0.22l2.39-0.96c0.5,0.38,1.03,0.7,1.62,0.94l0.36,2.54 c0.05,0.24,0.24,0.41,0.48,0.41h3.84c0.24,0,0.44-0.17,0.47-0.41l0.36-2.54c0.59-0.24,1.13-0.56,1.62-0.94l2.39,0.96 c0.22,0.08,0.47,0,0.59-0.22l1.92-3.32c0.12-0.22,0.07-0.47-0.12-0.61L19.14,12.94z M12,15.6c-1.98,0-3.6-1.62-3.6-3.6 s1.62-3.6,3.6-3.6s3.6,1.62,3.6,3.6S13.98,15.6,12,15.6z"/></svg>
            </button>
        </div>
    </header>

    <main>
        <div class="chat-panel">
            <div id="provider-belt">
                <span class="belt-label">AI Pipeline</span>
                <div id="pills-container" style="display:flex; gap:8px;"></div>
            </div>

            <div id="chat-area">
                <div class="message system-msg">
                    Welcome to the <strong>Machina-Watch Dashboard</strong>.
                    <br>I am your local system agent. How can I assist you today?
                </div>
            </div>

            <div id="input-container">
                <div class="input-box-wrapper">
                    <input type="text" id="input-box" placeholder="Ask about CPU, Memory, or System Health..." autocomplete="off">
                    <button class="send-btn" onclick="handleSend()">ASK</button>
                </div>
                <div class="quick-actions">
                    <button class="action-chip" onclick="quickAsk('summarize status')">Status</button>
                    <button class="action-chip" onclick="quickAsk('top processes')">Processes</button>
                    <button class="action-chip" onclick="quickAsk('any warnings?')">Insights</button>
                </div>
            </div>
        </div>

        <div class="right-sidebar">
            <div class="sidebar-section" id="telegram-sidebar" style="display:none; background: linear-gradient(to bottom, rgba(0,136,204,0.03), transparent);">
                <div style="display:flex; justify-content:space-between; align-items:center; margin-bottom:12px;">
                    <h3 style="margin:0; color:var(--telegram-color);">Telegram Bot <span class="section-icon">✈️</span></h3>
                    <div id="tg-conn-status" style="font-size:0.7rem; font-weight:700;">OFFLINE</div>
                </div>
                <div style="display:grid; grid-template-columns: 1fr 1fr; gap:10px; margin-bottom:12px;">
                    <div class="stat-mini">
                        <div class="label">Received</div>
                        <div id="tg-recv" class="val">0</div>
                    </div>
                    <div class="stat-mini">
                        <div class="label">Sent</div>
                        <div id="tg-sent" class="val">0</div>
                    </div>
                </div>
                <div id="tg-last-act" style="font-size:0.7rem; color:var(--text-light);">No activity yet.</div>
                <div id="tg-error" style="font-size:0.7rem; color:var(--error-color); margin-top:8px; display:none;"></div>
            </div>
            <style>
                .stat-mini { background: #F9F9F9; padding: 8px; border-radius: 4px; border: 1px solid #EEE; }
                .stat-mini .label { font-size: 0.65rem; text-transform: uppercase; color: var(--text-light); }
                .stat-mini .val { font-size: 1.1rem; font-weight: 700; color: var(--telegram-color); }
            </style>
            <div class="sidebar-section">
                <h3>Insights & Alerts <span class="section-icon">⬤</span></h3>
                <div id="insights-list">
                    <!-- Dynamic Insights -->
                </div>
            </div>
            <div class="sidebar-section">
                <h3>Storage Volumes <span class="section-icon">📁</span></h3>
                <div id="disk-charts">
                    <!-- Dynamic Disk Charts -->
                </div>
            </div>
        </div>
    </main>

    <div id="settings-overlay">
        <div id="settings-modal" class="modal">
            <div class="modal-header">
                <h3>Settings</h3>
                <button class="close-btn" onclick="toggleSettings()">×</button>
            </div>
            <div id="settings-form-content">
                <!-- Dynamic Form -->
            </div>
            <div class="modal-footer">
                <button class="btn-cancel" onclick="toggleSettings()">Cancel</button>
                <button class="btn-save" onclick="saveSettings()">Save Configuration</button>
            </div>
        </div>
    </div>

    <script>
        const chatArea = document.getElementById('chat-area');
        const inputBox = document.getElementById('input-box');
        const pillsContainer = document.getElementById('pills-container');
        const settingsOverlay = document.getElementById('settings-overlay');
        const settingsContent = document.getElementById('settings-form-content');
        let currentChain = [];
        let currentConfig = {};
        const renderedMessageIds = new Set();

        inputBox.addEventListener('keypress', (e) => { if(e.key === 'Enter') handleSend(); });

        async function toggleSettings() {
            if (settingsOverlay.style.display === 'flex') {
                settingsOverlay.style.display = 'none';
            } else {
                await fetchConfig();
                renderSettingsForm();
                settingsOverlay.style.display = 'flex';
            }
        }

        async function fetchConfig() {
            try {
                const res = await fetch('/api/config');
                currentConfig = await res.json();
            } catch (e) { console.error("Failed to fetch config", e); }
        }

        function renderSettingsForm() {
            settingsContent.innerHTML = `
                <div class="setting-section">
                    <h4>General Settings</h4>
                    <div class="form-row">
                        <div class="form-group">
                            <label>Port</label>
                            <input type="number" id="cfg-port" value="${currentConfig.port}">
                        </div>
                        <div class="form-group">
                            <label>Log Level</label>
                            <input type="text" id="cfg-log_level" value="${currentConfig.log_level}">
                        </div>
                    </div>
                    <div class="form-row">
                        <div class="form-group">
                            <label>Scan Interval (sec)</label>
                            <input type="number" id="cfg-scan_interval_seconds" value="${currentConfig.scan_interval_seconds}">
                        </div>
                        <div class="form-group">
                            <label>State Retention (min)</label>
                            <input type="number" id="cfg-state_retention_minutes" value="${currentConfig.state_retention_minutes}">
                        </div>
                    </div>
                    <div class="checkbox-group">
                        <input type="checkbox" id="cfg-enable_system_logs" ${currentConfig.enable_system_logs ? 'checked' : ''}>
                        <label>Enable System Logs (Journalctl)</label>
                    </div>
                </div>

                <div class="setting-section">
                    <h4>AI Engine</h4>
                    <div class="checkbox-group">
                        <input type="checkbox" id="cfg-ai-enabled" ${currentConfig.ai.enabled ? 'checked' : ''}>
                        <label>Enable AI Analysis</label>
                    </div>
                    <div class="checkbox-group">
                        <input type="checkbox" id="cfg-ai-try_openai_first" ${currentConfig.ai.try_openai_first ? 'checked' : ''}>
                        <label>Try OpenAI before Ollama</label>
                    </div>
                    <div class="form-group">
                        <label>Request Timeout (seconds)</label>
                        <input type="number" id="cfg-ai-request_timeout_seconds" value="${currentConfig.ai.request_timeout_seconds}">
                    </div>
                </div>

                <div class="setting-section">
                    <h4>Ollama (Local AI)</h4>
                    <div class="form-group">
                        <label>Base URL</label>
                        <input type="text" id="cfg-ollama-base_url" value="${currentConfig.ai.ollama?.base_url || ''}">
                    </div>
                    <div class="form-group">
                        <label>Model Name</label>
                        <div style="display:flex; gap:8px;">
                            <select id="cfg-ollama-model" style="flex-grow:1; padding:8px;">
                                <option value="${currentConfig.ai.ollama?.model || ''}">${currentConfig.ai.ollama?.model || 'Select Model'}</option>
                            </select>
                            <button id="refresh-ollama" onclick="refreshModels('ollama')" style="padding:0 12px; font-size:0.8rem; border:1px solid var(--border-color); border-radius:4px; cursor:pointer;">Refresh</button>
                        </div>
                    </div>
                </div>

                <div class="setting-section">
                    <h4>OpenAI (Remote AI)</h4>
                    <div class="form-group">
                        <label>API Key (supports env:VAR_NAME)</label>
                        <input type="text" id="cfg-openai-api_key" value="${currentConfig.ai.openai?.api_key || ''}">
                    </div>
                    <div class="form-group">
                        <label>Model Name</label>
                        <div style="display:flex; gap:8px;">
                            <select id="cfg-openai-model" style="flex-grow:1; padding:8px;">
                                <option value="${currentConfig.ai.openai?.model || ''}">${currentConfig.ai.openai?.model || 'Select Model'}</option>
                            </select>
                            <button id="refresh-openai" onclick="refreshModels('openai')" style="padding:0 12px; font-size:0.8rem; border:1px solid var(--border-color); border-radius:4px; cursor:pointer;">Refresh</button>
                        </div>
                    </div>
                </div>

                <div class="setting-section">
                    <h4>Telegram Bot</h4>
                    <div class="checkbox-group">
                        <input type="checkbox" id="cfg-tg-enabled" ${currentConfig.telegram?.enabled ? 'checked' : ''}>
                        <label>Enable Telegram Bot</label>
                    </div>
                    <div class="form-group">
                        <label>Bot Token (supports env:VAR_NAME)</label>
                        <input type="text" id="cfg-tg-token" value="${currentConfig.telegram?.bot_token || ''}">
                    </div>
                    <div class="form-row">
                        <div class="form-group">
                            <label>Poll Interval (sec)</label>
                            <input type="number" id="cfg-tg-poll" value="${currentConfig.telegram?.poll_interval_seconds || 25}">
                        </div>
                        <div class="form-group">
                            <label>Timeout (sec)</label>
                            <input type="number" id="cfg-tg-timeout" value="${currentConfig.telegram?.request_timeout_seconds || 20}">
                        </div>
                    </div>
                    <div class="form-group">
                        <label>Allowed User IDs (comma-separated)</label>
                        <input type="text" id="cfg-tg-users" value="${(currentConfig.telegram?.allowed_user_ids || []).join(', ')}">
                    </div>
                    <div class="form-group">
                        <label>Allowed Chat IDs (comma-separated)</label>
                        <input type="text" id="cfg-tg-chats" value="${(currentConfig.telegram?.allowed_chat_ids || []).join(', ')}">
                    </div>
                </div>
            `;
        }

        async function refreshModels(provider) {
            const btn = document.getElementById(`refresh-${provider}`);
            btn.textContent = "...";
            btn.disabled = true;
            
            let url, body;
            if (provider === 'ollama') {
                url = '/api/models/ollama';
                body = { base_url: document.getElementById('cfg-ollama-base_url').value };
            } else {
                url = '/api/models/openai';
                body = { 
                    base_url: "https://api.openai.com/v1", 
                    api_key: document.getElementById('cfg-openai-api_key').value 
                };
            }

            try {
                const res = await fetch(url, {
                    method: 'POST',
                    headers: { 'Content-Type': 'application/json' },
                    body: JSON.stringify(body)
                });
                if (!res.ok) throw new Error(await res.text());
                const models = await res.json();
                const select = document.getElementById(`cfg-${provider}-model`);
                const current = select.value;
                select.innerHTML = models.map(m => `<option value="${m}" ${m === current ? 'selected' : ''}>${m}</option>`).join('');
            } catch (e) {
                alert(`Error: ${e.message}`);
            } finally {
                btn.textContent = "Refresh";
                btn.disabled = false;
            }
        }

        async function saveSettings() {
            const updatedConfig = {
                ...currentConfig,
                port: parseInt(document.getElementById('cfg-port').value),
                log_level: document.getElementById('cfg-log_level').value,
                scan_interval_seconds: parseInt(document.getElementById('cfg-scan_interval_seconds').value),
                state_retention_minutes: parseInt(document.getElementById('cfg-state_retention_minutes').value),
                enable_system_logs: document.getElementById('cfg-enable_system_logs').checked,
                ai: {
                    ...currentConfig.ai,
                    enabled: document.getElementById('cfg-ai-enabled').checked,
                    try_openai_first: document.getElementById('cfg-ai-try_openai_first').checked,
                    request_timeout_seconds: parseInt(document.getElementById('cfg-ai-request_timeout_seconds').value),
                    ollama: {
                        base_url: document.getElementById('cfg-ollama-base_url').value,
                        model: document.getElementById('cfg-ollama-model').value,
                    },
                    openai: {
                        ...currentConfig.ai.openai,
                        api_key: document.getElementById('cfg-openai-api_key').value,
                        model: document.getElementById('cfg-openai-model').value,
                    }
                },
                telegram: {
                    ...currentConfig.telegram,
                    enabled: document.getElementById('cfg-tg-enabled').checked,
                    bot_token: document.getElementById('cfg-tg-token').value,
                    poll_interval_seconds: parseInt(document.getElementById('cfg-tg-poll').value),
                    request_timeout_seconds: parseInt(document.getElementById('cfg-tg-timeout').value),
                    allowed_user_ids: document.getElementById('cfg-tg-users').value.split(',').map(s => parseInt(s.trim())).filter(n => !isNaN(n)),
                    allowed_chat_ids: document.getElementById('cfg-tg-chats').value.split(',').map(s => parseInt(s.trim())).filter(n => !isNaN(n)),
                    max_message_chars: currentConfig.telegram?.max_message_chars || 4000,
                    mode: currentConfig.telegram?.mode || "polling"
                }
            };

            try {
                const res = await fetch('/api/config', {
                    method: 'POST',
                    headers: { 'Content-Type': 'application/json' },
                    body: JSON.stringify(updatedConfig)
                });
                if (res.ok) {
                    appendMessage("Configuration saved successfully. Changes will take effect immediately.", false, "System");
                    toggleSettings();
                } else {
                    const err = await res.text();
                    alert("Failed to save config: " + err);
                }
            } catch (e) { alert("Error saving config: " + e); }
        }

        function updateSidebar(status) {
            // Update Telegram Panel
            const tgPanel = document.getElementById('telegram-sidebar');
            const tgHeader = document.getElementById('tg-header-status');
            if (status.telegram && status.telegram.enabled) {
                tgPanel.style.display = 'block';
                tgHeader.style.display = 'flex';
                
                const dot = document.getElementById('tg-dot');
                const connText = document.getElementById('tg-conn-status');
                if (status.telegram.connected) {
                    dot.className = 'dot active';
                    connText.textContent = 'ONLINE';
                    connText.style.color = 'var(--success-color)';
                } else {
                    dot.className = 'dot inactive';
                    connText.textContent = 'ERROR';
                    connText.style.color = 'var(--error-color)';
                }

                document.getElementById('tg-recv').textContent = status.telegram.messages_received;
                document.getElementById('tg-sent').textContent = status.telegram.messages_sent;
                
                const lastRecv = status.telegram.last_received_at;
                if (lastRecv) {
                    const d = new Date(lastRecv);
                    document.getElementById('tg-last-act').textContent = 'Last message: ' + d.toLocaleTimeString();
                }

                const err = document.getElementById('tg-error');
                if (status.telegram.last_error) {
                    err.textContent = status.telegram.last_error;
                    err.style.display = 'block';
                } else {
                    err.style.display = 'none';
                }
            } else {
                tgPanel.style.display = 'none';
                tgHeader.style.display = 'none';
            }

            if (!status.latest_snapshot) return;

            // 1. Update Insights
            const insightsContainer = document.getElementById('insights-list');
            insightsContainer.innerHTML = status.active_insights.map(i => `
                <div class="insight-card severity-${i.severity}">
                    <div class="category">${i.category}</div>
                    <div class="summary">${i.summary}</div>
                    <div class="action">${i.suggested_action}</div>
                </div>
            `).join('') || '<div style="color:var(--text-light); font-size:0.8rem;">No active alerts. System healthy.</div>';

            // 2. Update Disks
            const diskContainer = document.getElementById('disk-charts');
            diskContainer.innerHTML = status.latest_snapshot.disks.map(d => {
                const percent = Math.min(Math.max(d.usage_percent, 0), 100);
                let statusClass = '';
                if (percent > 90) statusClass = 'critical';
                else if (percent > 75) statusClass = 'warning';

                const totalGB  = (d.total_bytes / (1024**3)).toFixed(1);
                const freeGB   = (d.available_bytes / (1024**3)).toFixed(1);
                
                // Truncate long mount paths (e.g. UUIDs in /media)
                let displayMount = d.mount_point;
                if (displayMount.length > 30) {
                    const parts = displayMount.split('/');
                    const last = parts[parts.length - 1];
                    if (last.length > 20) {
                        displayMount = '.../' + last.substring(0, 8) + '...' + last.substring(last.length - 8);
                    } else {
                        displayMount = '.../' + last;
                    }
                }

                return `
                    <div class="disk-meter">
                        <div class="pie-container">
                            <svg viewBox="0 0 36 36" class="pie-chart">
                                <circle class="bg"   cx="18" cy="18" r="14" pathLength="100"/>
                                <circle class="used ${statusClass}" cx="18" cy="18" r="14"
                                    pathLength="100"
                                    stroke-dasharray="${percent.toFixed(1)} ${(100 - percent).toFixed(1)}"
                                    stroke-dashoffset="0"/>
                            </svg>
                        </div>
                        <div class="disk-info">
                            <div class="mount" title="${d.mount_point}">${displayMount}</div>
                            <div class="stats">${totalGB} GB Total · ${freeGB} GB Free</div>
                        </div>
                    </div>
                `;
            }).join('');
        }

        async function updateStatus() {
            try {
                const res = await fetch('/api/status');
                const data = await res.json();
                document.getElementById('uptime-display').textContent = `Uptime: ${data.daemon_uptime_sec}s | Interval: ${data.current_scan_interval_sec}s`;
                
                updateSidebar(data);

                // Update pills if chain changed
                if (JSON.stringify(currentChain) !== JSON.stringify(data.provider_chain)) {
                    currentChain = data.provider_chain;
                    renderPills();
                }

                // Update Chat History
                if (data.chat_history) {
                    let added = false;
                    data.chat_history.forEach(msg => {
                        const id = msg.timestamp + msg.text;
                        if (!renderedMessageIds.has(id)) {
                            appendMessage(msg.text, msg.is_user, msg.provider, msg.channel, msg.timestamp);
                            renderedMessageIds.add(id);
                            added = true;
                        }
                    });
                    if (added) {
                        chatArea.scrollTop = chatArea.scrollHeight;
                    }
                }
            } catch (e) { console.error("Status update failed", e); }
        }

        function renderPills() {
            pillsContainer.innerHTML = '';
            currentChain.forEach((name, idx) => {
                const pill = document.createElement('div');
                pill.className = 'provider-pill';
                pill.id = `pill-${idx}`;
                pill.textContent = name;
                pillsContainer.appendChild(pill);
                if (idx < currentChain.length - 1) {
                    const arrow = document.createElement('span');
                    arrow.innerHTML = '&#8250;';
                    arrow.style.color = '#AAA';
                    pillsContainer.appendChild(arrow);
                }
            });
        }

        function resetPillStates() {
            document.querySelectorAll('.provider-pill').forEach(p => {
                p.classList.remove('state-thinking', 'state-success', 'state-error');
            });
        }

        function setPillThinking(idx) {
            const p = document.getElementById(`pill-${idx}`);
            if (p) p.classList.add('state-thinking');
        }

        function setPillOutcome(idx, isSuccess) {
            const p = document.getElementById(`pill-${idx}`);
            if (p) {
                p.classList.remove('state-thinking');
                p.classList.add(isSuccess ? 'state-success' : 'state-error');
            }
        }

        async function handleSend() {
            const question = inputBox.value.trim();
            if (!question) return;
            inputBox.value = '';
            
            // We NO LONGER append manually here to avoid double-rendering if the poll is fast.
            // Actually, for better UX we SHOULD append, but we must add to renderedMessageIds instantly.
            // But we don't have the timestamp yet.
            // Solution: The poll will catch it. If we want instant, we'd need fake IDs.
            // Let's rely on the 5s poll for now, or append with a temporary ID.
            
            resetPillStates();
            
            // Start the thinking animation - realistically we don't know the exact timing,
            // so we pulse all until we get the answer. 
            // Better: Pulse the first one.
            setPillThinking(0);
            
            try {
                const start = Date.now();
                const res = await fetch('/api/chat', {
                    method: 'POST',
                    headers: { 'Content-Type': 'application/json' },
                    body: JSON.stringify({ question })
                });
                const data = await res.json();
                
                // Figure out who answered
                let winningIdx = -1;
                let providerName = "";
                if (data.source === "LocalRules") {
                    winningIdx = currentChain.findIndex(c => c === "Local Rules");
                    providerName = "Rule Engine";
                } else if (data.source.Ollama) {
                    winningIdx = currentChain.findIndex(c => c.includes("Ollama"));
                    providerName = `Ollama (${data.source.Ollama})`;
                } else if (data.source.OpenAI) {
                    winningIdx = currentChain.findIndex(c => c.includes("OpenAI"));
                    providerName = `OpenAI (${data.source.OpenAI})`;
                }

                // Update Outcomes
                for (let i = 0; i < currentChain.length; i++) {
                    if (i < winningIdx) setPillOutcome(i, false);
                    else if (i === winningIdx) setPillOutcome(i, true);
                }

                appendMessage(data.text, false, providerName);
            } catch (e) {
                resetPillStates();
                appendMessage("An error occurred while contacting the system agent.", false);
            }
        }

        function appendMessage(text, isUser, source, channel, timestamp) {
            const div = document.createElement('div');
            div.className = 'message ' + (isUser ? 'user-msg' : 'system-msg');
            if (channel && channel !== "Web UI") div.classList.add('has-tag');
            div.textContent = text;
            
            if (channel && channel !== "Web UI") {
                const tag = document.createElement('div');
                tag.className = 'channel-tag';
                tag.textContent = channel;
                div.appendChild(tag);
            }

            if (source) {
                const s = document.createElement('span');
                s.className = 'sys-source';
                s.textContent = "Answered via " + source;
                div.appendChild(s);
            }
            chatArea.appendChild(div);
            
            if (timestamp) {
                const id = timestamp + text;
                renderedMessageIds.add(id);
            }
            
            chatArea.scrollTop = chatArea.scrollHeight;
        }

        function quickAsk(q) {
            inputBox.value = q;
            handleSend();
        }

        setInterval(updateStatus, 5000);
        updateStatus();
    </script>
</body>
</html>"#)
}
