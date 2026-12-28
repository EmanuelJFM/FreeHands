"""Install playwright and Chromium, then run python3 tests/ui.py after cargo build."""

from e2e import lab
from playwright.sync_api import sync_playwright, expect
import os

with lab() as (url, base), sync_playwright() as pw:
    (base / "Test").mkdir()
    browser = pw.chromium.launch(
        executable_path=os.getenv("CHROMIUM", "/usr/bin/chromium"),
        args=["--no-sandbox"],
    )
    pc = browser.new_page(viewport={"width": 1280, "height": 900})
    phone = browser.new_page(
        viewport={"width": 390, "height": 844}, ignore_https_errors=True
    )
    errors = []
    for page in [pc, phone]:
        page.on("pageerror", lambda err: errors.append(str(err)))
        page.set_default_timeout(10000)
    pc.goto(url)
    pc.locator("#pause").click()
    expect(pc.locator("#pause")).to_have_text("Pausar")
    pc.fill("#alias", "Descargas")
    pc.fill("#path", str(base / "Test"))
    pc.get_by_text("Agregar", exact=True).click()
    expect(pc.locator("#folders")).to_contain_text("Descargas")
    pc.click("#models")
    pc.click("#save")
    expect(pc.locator("#current")).to_contain_text("test")
    pc.click("#invite")
    pc.locator("#code").wait_for()
    link = pc.input_value("#link")
    assert phone.goto(link).status == 200
    phone.click("#pair")
    phone.locator("#number").wait_for()
    expect(pc.locator("#match")).to_have_text(phone.inner_text("#number"))
    pc.click("#approve")
    pc.locator("input[type=checkbox]").check()
    phone.locator(".shortcut").click()
    expect(phone.locator("#message")).to_contain_text("Simulación")
    phone.fill("#question", "Abre Descargas")
    phone.click("#ask")
    phone.locator("#confirm").wait_for()
    assert phone.evaluate("document.body.scrollWidth<=innerWidth")
    if os.getenv("SHOTS"):
        pc.screenshot(path="/tmp/pc.png", full_page=True)
        phone.screenshot(path="/tmp/mobile.png", full_page=True)
    phone.click("#confirm")
    expect(phone.locator("#message")).to_contain_text("Simulación")
    expect(pc.locator("#history p")).to_have_count(2)
    pc.get_by_text("Revocar", exact=True).click()
    expect(phone.locator("#message")).to_contain_text("revocado")
    assert not errors, errors
    print("UI OK: pairing, approval, shortcut, AI, history, revocation")
    browser.close()
