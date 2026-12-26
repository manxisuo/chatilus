"""Run after npm run build with Python Playwright and Chromium installed.

Exercises the built Vue app with a local, deterministic Tauri bridge.
No real conversations, network, or desktop session are required.
"""
import re
from pathlib import Path
from urllib.parse import urlsplit

from playwright.sync_api import expect, sync_playwright

DIST = Path(__file__).resolve().parents[1] / "dist"

BRIDGE = r"""(() => {
  Object.defineProperty(navigator, "clipboard", {value: {
    writeText: async value => { window.copied = value; }
  }});
  const now = 1798203600;
  const chats = ["城市夜景", "旅行照片", "家庭相册"].map((title, i) => ({
    id: "chatgpt::" + i, title, source: "chatgpt", message_count: 24,
    create_time: now - 3600, update_time: now - i, tags: [], is_starred: false,
    source_path: "/example", activity_month: "2026-12", has_images: true,
  }));
  const images = chats.map((chat, i) => ({
    conversation_id: chat.id, conversation_title: chat.title, message_id: chat.id + "::m21",
    source: "generated", path: "img" + i, file_key: "file-" + i,
    role: "tool", create_time: chat.update_time,
  }));
  // Hold specific requests until the test releases them in reverse order.
  const pending = new Map();
  window.hold = key => {
    let release;
    const promise = new Promise(resolve => { release = resolve; });
    pending.set(key, {promise, release});
  };
  window.release = key => {
    pending.get(key).release();
    pending.delete(key);
  };
  window.calls = [];
  window.__TAURI_INTERNALS__ = {
    metadata: {currentWindow: {label:"main"}, currentWebview: {label:"main"}},
    convertFileSrc: () => "/favicon.png",
    async invoke(cmd, args = {}) {
      const key = cmd + ":" + (args.query || args.conversationId || args.imageKind || "");
      const gate = pending.get(key);
      const delayed = gate && !gate.started;
      window.calls.push(key);
      if (delayed) {
        gate.started = true;
        await gate.promise;
      }
      const chat = chats.find(c => c.id === args.conversationId);
      switch (cmd) {
        case "list_import_guides": return [{
          source:"chatgpt", importer_id:"chatgpt", display_name:"ChatGPT", support_status:"stable",
          recognition_hint:"自动识别", methods:[
            {id:"directory",label:"选择目录",kind:"directory"},{id:"zip", label:"选择 ZIP",kind:"file"}
          ]
        }];
        case "get_stats": return {
          conversation_count: 3, message_count: 72, image_count: 3,
          generated_image_count: 3, upload_image_count: 0,
          conversation_counts_by_source: [{source:"chatgpt", count:3}],
          image_counts_by_source: [{source:"chatgpt", count:3}],
        };
        case "list_conversations": return chats.filter(c => c.title.includes(args.query || ""));
        case "get_conversation": return chat;
        case "get_messages": return Array.from({length:24}, (_, i) => ({
          id: chat.id + "::m" + i, role: i % 2 ? "assistant" : "user",
          conversation_id: chat.id, content: (delayed ? "旧响应 " : "") + chat.title + " 消息 " + i +
            (i === 1 ? "\n\n测试**查找** · [a+b]\n\n```js\nlet n = 2;\n```" : ""),
          create_time: now - 2400 + i * 100, is_starred: false,
          attachments: i === 21 ? [
            {path:"another", file_key:"other", source:"generated"},
            images.find(item => item.conversation_id === chat.id)
          ] : [],
        }));
        case "search_messages": return [{
          message_id: chats[0].id + "::m20", conversation_id: chats[0].id,
          conversation_title: chats[0].title, role:"user", source:"chatgpt",
          snippet: args.query, create_time: now,
        }];
        case "list_images": return args.imageKind === "upload" || args.offset ? [] : images;
        case "list_timeline": return chats;
        case "list_timeline_months": return [{month:"2026-12", conversation_count:3, image_count:3}];
        default: return [];
      }
    }
  };
})()"""


def serve(route):
    path = urlsplit(route.request.url).path.lstrip("/") or "index.html"
    file = (DIST / path).resolve()
    if file.is_relative_to(DIST) and file.is_file():
        route.fulfill(path=file)
    else:
        route.abort()


def check(page):
    def nav(name):
        page.locator(".nav-tab", has_text=name).click()

    def hold(key):
        page.evaluate("key => window.hold(key)", key)

    def release(key):
        page.evaluate("key => window.release(key)", key)
        page.evaluate("() => new Promise(resolve => requestAnimationFrame(() => requestAnimationFrame(resolve)))")

    def requested(key):
        page.wait_for_function("key => window.calls.includes(key)", arg=key)

    page.set_default_timeout(4000)
    page.route("**/*", serve)
    page.add_init_script(BRIDGE)
    page.goto("http://localhost:46219/")
    items = page.locator(".conversation-item")
    body = page.locator("article.message").first
    expect(body).to_contain_text("城市夜景")
    slow = "get_messages:chatgpt::1"
    hold(slow)
    items.nth(1).click()
    requested(slow)
    items.nth(2).click()
    expect(body).to_contain_text("家庭相册")
    release(slow)
    expect(body).to_contain_text("家庭相册")
    expect(page.locator(".message-view h2")).to_have_text("家庭相册")

    # A delayed A response must not overwrite a newer response for A.
    hold(slow)
    page.evaluate("() => { window.calls = []; }")
    items.nth(1).click()
    requested(slow)
    items.nth(0).click()
    expect(body).to_contain_text("城市夜景")
    items.nth(1).click()
    expect(body).to_contain_text("旅行照片")
    release(slow)
    expect(body).not_to_contain_text("旧响应")

    title = page.get_by_placeholder("筛选标题…")
    slow = "list_conversations:旅行"
    hold(slow)
    title.fill("旅行")
    requested(slow)
    title.fill("城")
    title.fill("城市")
    expect(items).to_have_count(1)
    release(slow)
    expect(items.first).to_contain_text("城市夜景")
    title.fill("")
    expect(items).to_have_count(3)

    search = page.get_by_placeholder("全文搜索消息…")
    pending = "search_messages:取消"
    hold(pending)
    search.fill("取消")
    search.press("Enter")
    requested(pending)
    search.press("Escape")
    release(pending)
    expect(search).to_have_value("")
    expect(page.locator(".search-results")).to_have_count(0)

    slow = "search_messages:旧查询"
    hold(slow)
    nav("时间线")
    search.fill("旧查询")
    search.press("Enter")
    requested(slow)
    expect(page.locator(".nav-tab.active")).to_have_text("对话")
    expect(page.locator(".search-results .el-skeleton")).to_be_visible()
    nav("图片")
    search.fill("新查询")
    search.press("Enter")
    expect(page.locator(".search-hit")).to_contain_text("新查询")
    release(slow)
    expect(page.locator(".search-hit")).to_contain_text("新查询")
    page.locator(".search-hit").click()
    expect(page.locator(".message.highlighted")).to_contain_text("消息 20")

    nav("图片")
    slow = "list_images:upload"
    hold(slow)
    page.locator(".kind-chip", has_text="仅上传").click()
    requested(slow)
    page.locator(".kind-chip", has_text="仅生成").click()
    expect(page.locator(".card-meta")).to_have_count(3)
    release(slow)
    expect(page.locator(".card-meta")).to_have_count(3)
    page.locator(".card-meta").first.click()
    page.get_by_role("button", name="定位到原消息").click()
    expect(search).to_have_value("")
    expect(page.locator(".message.highlighted")).to_contain_text("城市夜景 消息 21")
    expect(page.locator(".located-image img")).to_have_attribute("alt", "file-0")
    pictures = page.locator(".message.highlighted .attachments img")
    expect(pictures).to_have_count(2)
    for image in pictures.all():
        expect(image).to_have_js_property("complete", True)
    assert pictures.evaluate_all("""imgs => imgs.every(img => {
        const box = img.getBoundingClientRect(), row = img.closest('article').getBoundingClientRect();
        return box.width > 0 && box.height > 0 && box.left >= row.left && box.right <= row.right
            && box.top >= row.top && box.bottom <= row.bottom;
    })""")
    expect(page.locator(".located-image")).to_be_in_viewport()

    nav("图片")
    page.locator(".thumb-btn").first.click()
    page.keyboard.press("ArrowRight")
    page.locator(".open-conv-btn", has_text="定位到原消息").click()
    expect(page.locator(".message.highlighted")).to_contain_text("旅行照片 消息 21")
    expect(page.locator(".located-image img")).to_have_attribute("alt", "file-1")
    expect(page.locator(".located-image")).to_be_in_viewport()

    page.locator(".messages").evaluate("el => el.scrollTo({top:0, behavior:'instant'})")
    expect(page.locator(".located-image")).not_to_be_in_viewport()
    nav("图片")
    page.locator(".thumb-btn").nth(1).click()
    page.locator(".open-conv-btn", has_text="定位到原消息").click()
    expect(page.locator(".located-image")).to_be_in_viewport()


def check_reader(page, width):
    page.reload()
    panel = page.locator(".messages")
    expect(panel).to_be_visible()
    expect(page.locator(".message-view h2")).to_have_text("旅行照片")
    page.locator(".conversation-item").first.click()
    expect(page.locator(".message-view h2")).to_have_text("城市夜景")
    page.keyboard.press("Control+b")
    expect(page.locator(".sidebar")).to_be_hidden()
    page.keyboard.press("Control+b")
    grip = page.locator(".splitter")
    grip.press("ArrowRight")
    expect(grip).to_have_attribute("aria-valuenow", "292")
    page.locator(".source-picker").click()
    expect(page.locator(".source-options .source-nav-row").first).to_be_visible()
    page.locator(".source-options .source-nav-row").first.click()
    page.keyboard.press("Control+k")
    expect(page.get_by_placeholder("全文搜索消息…")).to_be_focused()
    page.keyboard.press("Control+f")
    find = page.locator(".find-bar input")
    expect(find).to_be_focused()
    find.fill("测试查找")
    expect(page.locator(".find-bar")).to_contain_text("1 / 1")
    find.fill("[a+b]")
    expect(page.locator(".find-bar")).to_contain_text("1 / 1")
    find.fill("消息")
    expect(page.locator(".find-bar")).to_contain_text("1 / 24")
    find.press("Shift+Enter")
    expect(page.locator(".find-bar")).to_contain_text("24 / 24")
    find.press("Enter")
    expect(page.locator(".find-bar")).to_contain_text("1 / 24")
    find.press("Escape")
    expect(find).to_have_count(0)
    page.locator(".copy-code").click()
    assert page.evaluate("window.copied") == "let n = 2;\n"
    page.locator("summary.code-actions").click()
    expect(page.locator(".code-block pre")).to_be_hidden()
    page.locator("summary.code-actions").click()
    page.locator(".copy-message").first.click()
    assert page.evaluate("window.copied") == "城市夜景 消息 0"
    if width < 1180:
        page.get_by_role("button", name="对话侧栏").click()
    page.locator(".panel-tabs button", has_text="大纲").click()
    page.locator(".outline-row").nth(6).click()
    expect(page.locator(".message.highlighted")).to_contain_text("消息 12")
    expect(page.locator(".message.highlighted")).to_be_in_viewport()
    page.locator(".reader-nav button").nth(2).click()
    expect(page.locator(".message.highlighted")).to_contain_text("消息 14")
    expect(page.locator(".message.highlighted")).to_be_in_viewport()
    panel.evaluate("el => { el.dispatchEvent(new WheelEvent('wheel')); el.scrollTo({top:700,behavior:'instant'}) }")
    page.wait_for_function("document.querySelector('.messages').scrollTop === 700")
    for tab in ["时间线", "图片", "对话"]:
        page.locator(".nav-tab", has_text=tab).click()
    restored = panel.evaluate("el => el.scrollTop")
    assert abs(restored - 700) < 3, (width, restored)
    page.locator(".conversation-item").nth(1).click()
    expect(page.locator(".message-view h2")).to_have_text("旅行照片")
    page.locator(".conversation-item").first.click()
    expect(page.locator(".message-view h2")).to_have_text("城市夜景")
    page.wait_for_function("Math.abs(document.querySelector('.messages').scrollTop - 700) < 5")
    page.reload()
    expect(panel).to_be_visible()
    expect(grip).to_have_attribute("aria-valuenow", "292")
    page.wait_for_function("Math.abs(document.querySelector('.messages').scrollTop - 700) < 5")
    page.locator(".toolbar-btn", has_text="导入").click()
    expect(page.locator(".import-source-card")).to_have_count(1)
    page.locator(".import-source-card").click()
    expect(page.locator(".import-method-action")).to_have_count(2)


def check_palette(page):
    page.reload()
    root = page.locator("html")
    expect(root).to_have_attribute("data-palette", "teal")
    rail = page.locator(".nav-tabs")
    expect(rail).to_have_css("flex-direction", "column")
    panel = page.locator(".messages")
    expect(panel).to_be_visible()
    panel.evaluate("el => el.scrollTop = 510")
    for name, color in [("靛蓝", "indigo"), ("深海蓝", "ocean"), ("孔雀青", "teal")]:
        button = page.get_by_role("button", name=name, exact=True)
        button.click()
        expect(root).to_have_attribute("data-palette", color)
        expect(button).to_have_attribute("aria-pressed", "true")
        assert abs(panel.evaluate("el => el.scrollTop") - 510) < 3
        page.emulate_media(color_scheme="dark")
        expect(root).to_have_attribute("data-theme", "dark")
        expect(root).to_have_attribute("data-palette", color)
        page.emulate_media(color_scheme="light")
    page.get_by_role("button", name="靛蓝", exact=True).click()
    page.reload()
    expect(root).to_have_attribute("data-palette", "indigo")
    page.get_by_role("button", name="孔雀青", exact=True).click()
    grip = page.locator(".splitter")
    box = grip.bounding_box()
    x = box["x"] + box["width"] / 2
    page.mouse.move(x, box["y"] + 30)
    page.mouse.down()
    page.mouse.move(x + 14, box["y"] + 30)
    page.mouse.up()
    expect(grip).to_have_attribute("aria-valuenow", "306")
    grip.dblclick()
    expect(grip).to_have_attribute("aria-valuenow", "280")


def check_display(page):
    page.reload()
    page.emulate_media(color_scheme="dark")
    expect(page.locator("html")).to_have_attribute("data-theme", "dark")
    page.locator(".toolbar-more").click()
    page.get_by_text("阅读与布局", exact=True).click()
    dialog = page.locator(".reading-settings")
    expect(dialog).to_be_visible()
    dialog.locator("input[type=range]").first.press("End")
    dialog.locator("input[type=range]").last.press("Home")
    dialog.locator(".el-switch").click()
    page.keyboard.press("Escape")
    expect(dialog).to_be_hidden()
    page.reload()
    expect(page.locator(".message-markdown").first).to_have_css("font-size", "22px")
    expect(page.locator(".message").first).to_have_css("max-width", "600px")
    expect(page.locator(".conversation-item").first).to_have_css("padding-top", "6px")
    page.emulate_media(color_scheme="light")
    expect(page.locator("html")).to_have_attribute("data-theme", "light")
    page.route("**/large.svg", lambda route: route.fulfill(
        content_type="image/svg+xml",
        body='<svg xmlns="http://www.w3.org/2000/svg" width="1800" height="1200"><rect width="100%" height="100%" fill="teal"/></svg>'
    ))
    page.evaluate("""() => {
      const bridge = window.__TAURI_INTERNALS__, invoke = bridge.invoke;
      bridge.convertFileSrc = () => "/large.svg";
      let once = true;
      bridge.invoke = async (cmd, args) => {
        if (cmd === 'get_messages') {
          const messages = await invoke(cmd, args);
          Object.assign(messages[3], {
            role: 'tool', content: '',
            attachments: [{path:'wide', file_key:'wide', source:'generated'}]
          });
          return messages;
        }
        if (cmd === 'list_images' && once) { once = false; throw new Error('offline'); }
        return invoke(cmd, args);
      }
    }""")
    page.locator(".conversation-item").nth(1).click()
    photo = page.locator('article img[alt="wide"]')
    photo.scroll_into_view_if_needed()
    expect(photo).to_have_js_property("naturalWidth", 1800)
    bounds = photo.evaluate("""img => {
      const article = img.closest('article');
      const box = el => el.getBoundingClientRect();
      const row = box(article), pic = box(img);
      return [row.height, pic.height, pic.top - box(article.previousElementSibling).bottom,
              box(article.nextElementSibling).top - pic.bottom, pic.left - row.left, row.right - pic.right];
    }""")
    assert bounds[0] >= bounds[1] > 0 and min(bounds[2:]) >= -0.5, bounds
    page.locator(".nav-tab", has_text="图片").click()
    page.locator(".retry button").click()
    page.locator(".kind-chip", has_text="仅上传").click()
    page.locator(".gallery-empty button").click()
    expect(page.locator(".thumb-media img")).to_have_count(3)
    page.locator(".thumb-size input").press("End")
    expect(page.locator(".thumb-btn").first).to_have_css("height", "240px")
    page.locator(".thumb-btn").first.click()
    zoom = page.locator(".zoom-controls")
    expect(zoom).to_contain_text("100%")
    page.keyboard.press("+")
    expect(zoom).to_contain_text("125%")
    page.locator(".canvas").dblclick()
    expect(zoom).to_contain_text("100%")
    page.locator(".canvas").dblclick()
    expect(zoom).to_contain_text("200%")
    expect(zoom).to_contain_text("1800 × 1200")
    image = page.locator(".canvas img")
    left = image.bounding_box()["x"]
    page.locator(".canvas").hover()
    page.mouse.down()
    page.mouse.move(page.viewport_size["width"] / 2 + 60, 320)
    page.mouse.up()
    page.wait_for_function("x => document.querySelector('.canvas img').getBoundingClientRect().left > x+40", arg=left)
    page.mouse.wheel(0, -100)
    expect(zoom).to_contain_text("250%")
    page.keyboard.press("ArrowRight")
    expect(zoom).to_contain_text("100%")
    page.keyboard.press("Escape")
    page.evaluate("""() => {
      const bridge = window.__TAURI_INTERNALS__, invoke = bridge.invoke;
      let once = true;
      window.offsets = [];
      bridge.invoke = async (cmd, args) => {
        if (cmd === 'list_timeline_months') {
          if (once) { once = false; throw new Error("offline"); }
          return [{month:'2026-12', conversation_count:80}, {month:'2025-06', conversation_count:1}];
        }
        if (cmd !== 'list_timeline') return invoke(cmd, args);
        const [c] = await invoke(cmd, args);
        if (args.month) return [{...c, id:'old', activity_month:args.month, title:'往年会话'}];
        window.offsets.push(args.offset);
        return args.offset ? [] : Array.from({length:80}, (_,i) => ({...c,id:'row'+i}));
      }
    }""")
    page.locator(".nav-tab", has_text="时间线").click()
    page.locator(".timeline-error button").click()
    page.locator(".month-nav-title select").select_option("2025")
    expect(page.get_by_text("往年会话").first).to_be_in_viewport()
    page.locator(".timeline-feed").evaluate("el => el.scrollTop = el.scrollHeight")
    page.wait_for_function("window.offsets.includes(80)")
    assert 81 not in page.evaluate("window.offsets")
    page.locator(".month-nav-title button").click()
    expect(page.locator(".month-nav-item").first).to_have_class(re.compile("cl-nav-item-active"))


if __name__ == "__main__":
    with sync_playwright() as playwright:
        browser = playwright.chromium.launch()
        for width, height in [(1280, 860), (1024, 640)]:
            page = browser.new_page(locale="zh-CN", viewport={"width": width, "height": height})
            errors = []
            page.on("pageerror", lambda error: errors.append(error))
            check(page)
            check_reader(page, width)
            check_palette(page)
            check_display(page)
            assert not errors, errors
            page.close()
            print(f"{width}x{height} passed")
        browser.close()
        print("Chatilus navigation and race checks passed.")
