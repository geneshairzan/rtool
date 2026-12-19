//! Custom CSS matching rmux's dark "Antigravity" look.

pub const CUSTOM_CSS: &str = r#"
window {
    background-color: #131418;
}

headerbar {
    background-color: #131418;
    border-bottom: 1px solid #1c1e24;
    min-height: 38px;
    padding: 0 12px;
}

/* Tool sidebar */
.tool-sidebar {
    background-color: #111215;
    border-right: 1px solid #1c1e24;
}

.tool-list {
    background: transparent;
    padding: 6px 0;
}

.tool-row {
    border-radius: 8px;
    margin: 3px 10px;
    border: 1px solid transparent;
    transition: background-color 100ms ease;
}

.tool-row:hover {
    background-color: #16171d;
}

.tool-row:selected {
    background-color: #1f2129;
    border: 1px solid #282a35;
}

.tool-title {
    font-weight: 600;
    font-size: 12.5px;
    color: #d1d5db;
}

.tool-row:selected .tool-title {
    color: #ffffff;
}

.tool-icon {
    color: #8c909e;
}

.tool-row:selected .tool-icon {
    color: #ffffff;
}

/* Sidebar footer: full-bleed top border, Settings row vertically centered */
.sidebar-footer {
    border-top: 1px solid #18191f;
    padding: 6px 8px 8px 8px;
}

.sidebar-settings-btn {
    border-radius: 8px;
    min-height: 32px;
}

.sidebar-settings-btn:hover {
    background-color: #1c1e26;
}

.sidebar-settings-row {
    padding: 6px 8px;
}

.sidebar-settings-icon {
    color: #8c909e;
    font-size: 14px;
}

.sidebar-settings-label {
    font-size: 12.5px;
    font-weight: 500;
    color: #8c909e;
}

.sidebar-settings-btn:hover .sidebar-settings-icon,
.sidebar-settings-btn:hover .sidebar-settings-label {
    color: #f0f1f5;
}

/* Settings modal (Antigravity style) */
.antigravity-modal {
    background-color: #131418;
    border: 1px solid #232530;
    border-radius: 12px;
}

.antigravity-settings-sidebar {
    background-color: #111215;
    border-right: 1px solid #1c1e24;
    padding: 20px 16px;
}

.antigravity-nav-btn {
    border-radius: 8px;
    padding: 8px 12px;
    font-size: 13px;
    color: #8c909e;
    font-weight: 500;
    margin-bottom: 4px;
    transition: background-color 100ms ease;
}

.antigravity-nav-btn:hover {
    background-color: #191b22;
    color: #e5e7eb;
}

.antigravity-nav-btn.active-nav {
    background-color: #232530;
    color: #ffffff;
    font-weight: 600;
}

.antigravity-divider {
    background-color: #1c1e24;
    min-width: 1px;
    opacity: 1;
}

.antigravity-settings-content {
    background-color: #131418;
}

.antigravity-content-title {
    font-size: 19px;
    font-weight: 700;
    color: #f0f1f5;
    letter-spacing: -0.2px;
}

.antigravity-content-desc {
    font-size: 12.5px;
    color: #7c808f;
    line-height: 1.5;
    margin-bottom: 10px;
}

.antigravity-card {
    background-color: #181920;
    border: 1px solid #232530;
    border-radius: 10px;
}

.antigravity-card-row {
    transition: background-color 100ms ease;
}

.antigravity-card-row:hover {
    background-color: #1d1e26;
}

.antigravity-card-sep {
    background-color: #20222c;
    min-height: 1px;
    opacity: 1;
}

.antigravity-row-title {
    font-size: 13px;
    font-weight: 600;
    color: #e5e7eb;
}

.antigravity-row-desc {
    font-size: 11.5px;
    color: #7c808f;
}

.antigravity-key-badge {
    font-family: monospace;
    font-size: 11px;
    font-weight: 600;
    color: #e5e7eb;
    background-color: #20222c;
    border: 1px solid #2c2f3c;
    padding: 4px 10px;
    border-radius: 6px;
}

.antigravity-edit-btn {
    min-width: 64px;
    font-size: 11px;
    border-radius: 6px;
    border: 1px solid #2c2f3c;
    background-color: #20222b;
    color: #d1d5db;
}

.antigravity-edit-btn:hover {
    background-color: #292c38;
    color: #ffffff;
}

.antigravity-edit-btn.active-edit {
    background-color: #2563eb;
    color: #ffffff;
    border-color: #3b82f6;
}

.antigravity-reset-btn {
    font-size: 11px;
    color: #8c909e;
}

.antigravity-reset-btn:hover {
    color: #ffffff;
}

/* Screenshot editor */
.screenshot-toolbar {
    background-color: #181920;
    border: 1px solid #232530;
    border-radius: 8px;
}

.screenshot-tool-btn {
    font-size: 11.5px;
    padding: 4px 8px;
}

.screenshot-tool-active {
    background-color: #2563eb;
    color: #ffffff;
}

.screenshot-tool-active:hover {
    background-color: #1d4ed8;
}

.screenshot-swatch-btn {
    padding: 2px;
    min-width: 22px;
    min-height: 22px;
    border: 1px solid #2c2f3c;
    border-radius: 4px;
}

/* Fullscreen area selector */
.region-hint {
    background-color: rgba(18, 19, 24, 0.9);
    color: #f0f1f5;
    padding: 8px 16px;
    border: 1px solid #2c2f3c;
    border-radius: 8px;
    font-size: 13px;
}

.region-actions {
    background-color: rgba(18, 19, 24, 0.9);
    padding: 8px 10px;
    border: 1px solid #2c2f3c;
    border-radius: 10px;
}
"#;
