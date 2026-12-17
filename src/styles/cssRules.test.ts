import { describe, expect, it } from 'vitest';

// Every stylesheet the app ships, read as text (the Vitest config keeps `.css?raw` real).
const sheets = import.meta.glob<string>('../**/*.css', {
  query: '?raw',
  import: 'default',
  eager: true,
});

/** Where a colour may be written down: the token files, which every theme and skin derive from. */
const PALETTES = new Set(['./tokens.css', './skins.css']);
const RAW_COLOUR = /#[0-9a-f]{3,8}\b|\b(?:rgb|hsl)a?\(/i;

describe('stylesheets', () => {
  it('finds the stylesheets', () => {
    expect(Object.keys(sheets).length).toBeGreaterThan(20);
  });

  it('take colours from tokens: a raw colour only ever defines a custom property', () => {
    const offenders = Object.entries(sheets).flatMap(([path, css]) =>
      PALETTES.has(path)
        ? []
        : css
            .split('\n')
            .map((line, index) => ({ line: line.trim(), at: `${path}:${index + 1}` }))
            .filter(({ line }) => RAW_COLOUR.test(line) && !line.includes('--'))
            .map(({ at, line }) => `${at} ${line}`),
    );
    expect(offenders).toEqual([]);
  });

  it('never set text in spaced capitals, which most of the ten languages do not have', () => {
    const offenders = Object.entries(sheets)
      .filter(([, css]) => /text-transform:\s*uppercase/.test(css))
      .map(([path]) => path);
    expect(offenders).toEqual([]);
  });

  it('never fight the cascade with !important', () => {
    const offenders = Object.entries(sheets)
      .filter(([, css]) => css.includes('!important'))
      .map(([path]) => path);
    expect(offenders).toEqual([]);
  });
});
