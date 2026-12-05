#!/usr/bin/env python3
"""Turn the WordPress page template (page-unfolder.php) into a self-contained
offline web app payload for the desktop build:
  - keep only the <!DOCTYPE html> ... </html> document
  - remove PHP server logic and admin/login-gated UI blocks
  - neutralise the server globals (logged-out, non-admin, no AJAX endpoint)
  - strip ads + reCAPTCHA (online-only)
  - repoint every CDN library (and the runtime loadScript() calls) at vendor/
Usage: python build_payload.py <page-unfolder.php> <out/index.html>
"""
import re, sys, os, base64

src = open(sys.argv[1], encoding='utf-8').read()

# 1) Keep just the HTML document (drops leading PHP + trailing get_footer()).
m0 = src.find('<!DOCTYPE html>')
m1 = src.rfind('</html>')
if m0 == -1 or m1 == -1:
    print('ERROR: could not find the HTML document bounds'); sys.exit(1)
doc = src[m0:m1+len('</html>')]

# 2) Keep the inner HTML of PHP if/else/endif blocks — only the PHP *tags* go
#    (step 4 collapses them). Deleting whole blocks orphaned elements that the
#    JS still references (makeDraggable, afterLoad, …) and crashed init; instead
#    we keep every element and hide the online-only ones with CSS (step 7).

# 3) Known JS-context server globals → safe offline values.
repl = [
    (r"<\?php\s+echo\s+is_user_logged_in\(\).*?\?>", 'false'),
    (r"<\?php\s+echo\s+current_user_can\('manage_options'\).*?\?>", 'false'),
    (r"<\?php\s+echo\s+\(int\)\s*get_current_user_id\(\);?\s*\?>", '0'),
]
for pat, val in repl:
    doc = re.sub(pat, val, doc, flags=re.S)

# 3b) The top-bar logo is emitted by a WordPress PHP block (get_custom_logo()),
#     which returns nothing offline — leaving the desktop app with no brand logo.
#     Swap the whole PHP logo block for a static, embedded copy of the real logo.
_logo = os.path.join(os.path.dirname(os.path.abspath(__file__)), 'brand', 'logo3.png')
if os.path.exists(_logo):
    _b64 = base64.b64encode(open(_logo, 'rb').read()).decode()
    _logo_html = ('<div class="logo"><span style="display:flex;align-items:center">'
                  '<img src="data:image/png;base64,' + _b64 + '" alt="Papercraft Plaza"></span></div>')
    doc, _n = re.subn(r'<div class="logo">\s*<\?php.*?\?>\s*</div>',
                      lambda m: _logo_html, doc, count=1, flags=re.S)
    if _n == 0:
        print('  WARNING: logo PHP block not found — desktop app will have no logo')
else:
    print('  WARNING: brand/logo3.png missing — desktop app will have no logo')

# 4) Any remaining <?php ... ?> (echoes of nonces/urls inside quotes, stray tags)
#    collapse to empty — e.g. "<?php echo esc_url(...) ?>" becomes "".
doc = re.sub(r'<\?php.*?\?>', '', doc, flags=re.S)
doc = re.sub(r'<\?=.*?\?>', '', doc, flags=re.S)

# 5) Strip online-only third-party scripts (ads + reCAPTCHA).
doc = re.sub(r'<script[^>]*recaptcha[^>]*>\s*</script>', '', doc, flags=re.I)
doc = re.sub(r'<script[^>]*adsbygoogle[^>]*>\s*</script>', '', doc, flags=re.I)
doc = re.sub(r'<script[^>]*pagead[^>]*>.*?</script>', '', doc, flags=re.I|re.S)
# recaptcha widgets + ad units (leave surrounding markup; just drop the hooks)
doc = re.sub(r'<div class="g-recaptcha"[^>]*></div>', '', doc, flags=re.I)
doc = re.sub(r'<ins class="adsbygoogle"[\s\S]*?></ins>', '', doc, flags=re.I)
# login/register iframes point at WordPress (wp-login) — dead offline; PHP strip
# left a bare "&pc_style=1" src that 404s. Drop the iframes entirely.
doc = re.sub(r'<iframe id="pc-iframe-(?:login|register)"[\s\S]*?</iframe>', '', doc, flags=re.I)
doc = re.sub(r'<iframe id="pc-iframe-(?:login|register)"[\s\S]*?/>', '', doc, flags=re.I)

# 6) Repoint libraries at the local vendor/ copies (head tags + runtime loaders).
url_map = {
    'https://cdn.jsdelivr.net/npm/@tabler/icons-webfont@latest/tabler-icons.min.css': 'vendor/tabler-icons.min.css',
    'https://cdnjs.cloudflare.com/ajax/libs/three.js/r128/three.min.js': 'vendor/three.min.js',
    'https://cdn.jsdelivr.net/npm/three@0.128.0/examples/js/libs/fflate.min.js': 'vendor/fflate.min.js',
    'https://cdn.jsdelivr.net/npm/three@0.128.0/examples/js/loaders/TDSLoader.js': 'vendor/TDSLoader.js',
    'https://cdn.jsdelivr.net/npm/three@0.128.0/examples/js/loaders/FBXLoader.js': 'vendor/FBXLoader.js',
    'https://cdnjs.cloudflare.com/ajax/libs/jspdf/2.5.1/jspdf.umd.min.js': 'vendor/jspdf.umd.min.js',
    'https://cdnjs.cloudflare.com/ajax/libs/pdf-lib/1.17.1/pdf-lib.min.js': 'vendor/pdf-lib.min.js',
}
for a, b in url_map.items():
    doc = doc.replace(a, b)

# 7) Desktop app can't talk to a WordPress backend. Set offline globals and hide
#    the online-only UI (accounts, upload/login popups, ads, server-only buttons).
#    The elements stay in the DOM so nothing the JS references is ever null.
inject = (
    '<script>window.PC_AJAX_URL="";window.PC_OPS_NONCE="";window.PC_IS_DESKTOP=true;</script>\n'
    '<style id="pc-desktop-hide">\n'
    '#pc-auth-area,#pc-profile,#pc-loginbackground,#pc-loginpopup,#pc-registerpopup,\n'
    '#pc-forgotpopup,#pc-uploadpopup,#pc-pdupopup,\n'
    '#btn-upload-plaza,#btn-save-upload,#btn-set-thumb,#btn-admin-pdo,\n'
    '#pc-desktop-dl-item,#uz-desktop-note,\n'
    '.adsbygoogle,ins.adsbygoogle{display:none !important;}\n'
    '</style>\n'
)
# 8) Desktop file-open bridge: load a .pap that was double-clicked in the OS.
#    The Rust side (lib.rs) either stores the file as "pending" (pulled here once
#    PC is ready, for a cold start) or forwards it as an "open-pap" event (when the
#    app is already running). Either way we feed it to the web app's existing
#    PC.handleFile() via a synthetic File, so the web source needs no change. On the
#    web there is no window.__TAURI__, so wire() is a no-op.
#    Injected into <head> (before PC exists) with a retry loop — injecting before
#    </body> is unsafe because an in-page print function's template string also
#    contains a literal "</body>" that a naive replace would hit first.
pap_bridge = (
    '<script>\n'
    '(function(){\n'
    '  function openPapText(name, text){\n'
    '    try{\n'
    '      var fn = (name && /\\.pap$/i.test(name)) ? name : "model.pap";\n'
    '      var file = new File([text], fn, {type:"application/octet-stream"});\n'
    '      if(window.PC && typeof PC.handleFile === "function"){\n'
    '        PC.handleFile({ target: { files: [file] } });\n'
    '      }\n'
    '    }catch(e){ console.error("[pap-open] failed", e); }\n'
    '  }\n'
    '  window.__pcOpenPapText = openPapText;\n'
    '  function wire(){\n'
    '    var T = window.__TAURI__; if(!T) return;\n'
    '    try{\n'
    '      if(T.event && T.event.listen){\n'
    '        T.event.listen("open-pap", function(e){ if(e && e.payload){ openPapText(e.payload.name, e.payload.text); } });\n'
    '      }\n'
    '      if(T.core && T.core.invoke){\n'
    '        T.core.invoke("pap_take_pending").then(function(p){ if(p && p.text){ openPapText(p.name, p.text); } }).catch(function(){});\n'
    '      }\n'
    '    }catch(e){}\n'
    '  }\n'
    '  function ready(){\n'
    '    if(window.PC && typeof PC.handleFile === "function"){ wire(); }\n'
    '    else setTimeout(ready, 150);\n'
    '  }\n'
    '  if(document.readyState === "loading"){ window.addEventListener("DOMContentLoaded", ready); } else { ready(); }\n'
    '})();\n'
    '</script>\n'
)
doc = doc.replace('</head>', inject + pap_bridge + '</head>', 1)

open(sys.argv[2], 'w', encoding='utf-8').write(doc)
print('payload written:', len(doc), 'bytes')
# sanity: no server tags or online calls left
for bad in ['<?php', 'recaptcha/api.js', 'pagead2', 'cdn.jsdelivr.net/npm/@tabler',
            'cdnjs.cloudflare.com/ajax/libs/three', 'ajax/libs/jspdf', 'ajax/libs/pdf-lib']:
    if bad in doc:
        print('  WARNING left in payload:', bad)
