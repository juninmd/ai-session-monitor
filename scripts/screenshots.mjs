#!/usr/bin/env node
// Retakes the README pictures from the running interface, so they can follow the UI instead of
// ageing: the flyout on the mock backend (`?mock=demo`, fabricated readings, no account, no
// network), in pt-BR because the README is.
//
//   pnpm dev                       # in another terminal
//   node scripts/screenshots.mjs [http://127.0.0.1:1420]
//
// Needs Playwright with Chromium on the machine, like bench-boot.mjs (it is not a dependency of
// this repository). CHROMIUM_PATH picks a browser that is already installed.
import { mkdir } from 'node:fs/promises';
import { createRequire } from 'node:module';
import { fileURLToPath } from 'node:url';

const BASE = process.argv[2] ?? 'http://127.0.0.1:1420';
const OUT = fileURLToPath(new URL('../.github/assets/screenshots/', import.meta.url));
const READY = '.nx-fly[data-loaded]';

function loadChromium() {
  const require = createRequire(import.meta.url);
  for (const name of ['playwright', 'playwright-core']) {
    try {
      return require(name).chromium;
    } catch {
      // The next name, or the message below.
    }
  }
  console.error('Playwright is not installed here; see the comment at the top of this script.');
  process.exit(2);
}

/** The interface language is a setting, so the picture is reached the way a person would. */
async function speakPortuguese(page) {
  await page.getByRole('button', { name: 'Settings', exact: true }).click();
  await page.getByText('Monitoring and alerts').click();
  await page.selectOption('#set-language', 'pt-BR');
  await page.getByText('Idioma', { exact: true }).waitFor();
}

const openTool = (name) => async (page) => {
  await page.locator('.nx-tile', { hasText: name }).first().click();
};

// Each shot starts on a fresh page: no scroll position or open drawer leaks into the next one.
const SHOTS = [
  { name: 'home' },
  { name: 'home-light', skin: 'claro' },
  { name: 'list', view: 'list' },
  { name: 'detail', act: openTool('Claude Code') },
  {
    name: 'history',
    act: async (page) => {
      await openTool('Codex')(page);
      await page.getByRole('heading', { name: /Histórico/ }).evaluate((el) => {
        el.scrollIntoView({ block: 'start' });
      });
    },
  },
  { name: 'palette', act: (page) => page.keyboard.press('Control+k') },
  { name: 'settings', settings: true },
];

const browser = await loadChromium().launch({ executablePath: process.env.CHROMIUM_PATH });
await mkdir(OUT, { recursive: true });
for (const { name, skin = 'sistema', view = 'cards', settings, act } of SHOTS) {
  const context = await browser.newContext({
    viewport: { width: 432, height: 720 }, // the flyout's size in tauri.conf.json
    deviceScaleFactor: 1.5,
    colorScheme: 'dark',
    locale: 'pt-BR',
    timezoneId: 'America/Sao_Paulo',
    reducedMotion: 'reduce',
  });
  await context.addInitScript(
    ([skinId, viewMode]) => {
      localStorage.setItem('aism.skin', skinId);
      localStorage.setItem('aism.view', viewMode);
    },
    [skin, view],
  );
  const page = await context.newPage();
  await page.goto(`${BASE}/?mock=demo`);
  await page.locator(READY).waitFor();
  await speakPortuguese(page);
  if (!settings) {
    await page.keyboard.press('Escape');
    await page.keyboard.press('Escape');
    await page.locator('.nx-tile').first().waitFor();
    await page
      .locator('.nx-tile')
      .first()
      .evaluate(() => {
        // Closing the settings gives the focus back to the panel, which may scroll it.
        document.activeElement?.blur();
        for (const el of document.querySelectorAll('*')) if (el.scrollTop > 0) el.scrollTop = 0;
      });
    await act?.(page);
  }
  await page.waitForTimeout(600); // drawers and gauges settle
  await page.screenshot({ path: `${OUT}${name}.png` });
  console.log(`${name}.png`);
  await context.close();
}
await browser.close();
