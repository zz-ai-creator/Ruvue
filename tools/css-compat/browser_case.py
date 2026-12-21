"""One browser per invocation, with a new storage and document context per case."""
from contextlib import contextmanager


@contextmanager
def chrome(path):
    if path is None:
        yield None
        return
    from playwright.sync_api import sync_playwright
    with sync_playwright() as pw:
        browser = pw.chromium.launch(executable_path=path)
        try:
            yield browser
        finally:
            browser.close()


@contextmanager
def page_for(browser, width, height):
    context = browser.new_context(viewport={"width": width, "height": height}, device_scale_factor=1)
    try:
        yield context.new_page()
    finally:
        context.close()
