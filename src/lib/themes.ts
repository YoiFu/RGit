export const COLOR_KEYS = [
  'bg',
  'surface',
  'surface2',
  'border',
  'text',
  'muted',
  'accent',
  'accentText',
  'success',
  'warning',
  'danger',
  'addBg',
  'addFg',
  'delBg',
  'delFg',
  'selection',
] as const;

export type ColorKey = (typeof COLOR_KEYS)[number];

export interface Theme {
  id: string;
  name: string;
  dark: boolean;
  colors: Record<ColorKey, string>;
  lanes: string[];
}

const alpha = (hex: string, a: number) => {
  const n = parseInt(hex.slice(1), 16);
  return `rgba(${(n >> 16) & 255}, ${(n >> 8) & 255}, ${n & 255}, ${a})`;
};

function dark(
  id: string,
  name: string,
  c: Omit<Record<ColorKey, string>, 'addBg' | 'addFg' | 'delBg' | 'delFg' | 'selection'>,
  lanes: string[],
): Theme {
  return {
    id,
    name,
    dark: true,
    colors: {
      ...c,
      addBg: alpha(c.success, 0.14),
      addFg: c.success,
      delBg: alpha(c.danger, 0.14),
      delFg: c.danger,
      selection: alpha(c.accent, 0.2),
    },
    lanes,
  };
}

function light(
  id: string,
  name: string,
  c: Omit<Record<ColorKey, string>, 'addBg' | 'addFg' | 'delBg' | 'delFg' | 'selection'>,
  lanes: string[],
): Theme {
  return {
    id,
    name,
    dark: false,
    colors: {
      ...c,
      addBg: alpha(c.success, 0.12),
      addFg: c.success,
      delBg: alpha(c.danger, 0.1),
      delFg: c.danger,
      selection: alpha(c.accent, 0.14),
    },
    lanes,
  };
}

export const PRESETS: Theme[] = [
  dark(
    'github-dark',
    'GitHub Dark',
    {
      bg: '#0d1117', surface: '#161b22', surface2: '#21262d', border: '#30363d', text: '#e6edf3',
      muted: '#8b949e', accent: '#2f81f7', accentText: '#ffffff', success: '#3fb950', warning: '#d29922', danger: '#f85149',
    },
    ['#2f81f7', '#3fb950', '#d29922', '#f85149', '#a371f7', '#39c5cf', '#db61a2', '#e3b341'],
  ),
  light(
    'github-light',
    'GitHub Light',
    {
      bg: '#ffffff', surface: '#f6f8fa', surface2: '#eaeef2', border: '#d0d7de', text: '#1f2328',
      muted: '#656d76', accent: '#0969da', accentText: '#ffffff', success: '#1a7f37', warning: '#9a6700', danger: '#cf222e',
    },
    ['#0969da', '#1a7f37', '#bf8700', '#cf222e', '#8250df', '#1b7c83', '#bf3989', '#953800'],
  ),
  dark(
    'dracula',
    'Dracula',
    {
      bg: '#282a36', surface: '#21222c', surface2: '#343746', border: '#44475a', text: '#f8f8f2',
      muted: '#8f9bc4', accent: '#bd93f9', accentText: '#282a36', success: '#50fa7b', warning: '#f1fa8c', danger: '#ff5555',
    },
    ['#bd93f9', '#50fa7b', '#ff79c6', '#8be9fd', '#ffb86c', '#f1fa8c', '#ff5555', '#6272a4'],
  ),
  dark(
    'nord',
    'Nord',
    {
      bg: '#2e3440', surface: '#272c36', surface2: '#3b4252', border: '#434c5e', text: '#eceff4',
      muted: '#8e99ad', accent: '#88c0d0', accentText: '#2e3440', success: '#a3be8c', warning: '#ebcb8b', danger: '#bf616a',
    },
    ['#88c0d0', '#a3be8c', '#b48ead', '#ebcb8b', '#d08770', '#81a1c1', '#bf616a', '#8fbcbb'],
  ),
  dark(
    'catppuccin',
    'Catppuccin Mocha',
    {
      bg: '#1e1e2e', surface: '#181825', surface2: '#313244', border: '#45475a', text: '#cdd6f4',
      muted: '#9399b2', accent: '#cba6f7', accentText: '#1e1e2e', success: '#a6e3a1', warning: '#f9e2af', danger: '#f38ba8',
    },
    ['#cba6f7', '#a6e3a1', '#f5c2e7', '#89dceb', '#fab387', '#f9e2af', '#f38ba8', '#89b4fa'],
  ),
  dark(
    'tokyo-night',
    'Tokyo Night',
    {
      bg: '#1a1b26', surface: '#16161e', surface2: '#292e42', border: '#2f334d', text: '#c0caf5',
      muted: '#737aa2', accent: '#7aa2f7', accentText: '#1a1b26', success: '#9ece6a', warning: '#e0af68', danger: '#f7768e',
    },
    ['#7aa2f7', '#9ece6a', '#bb9af7', '#e0af68', '#7dcfff', '#f7768e', '#ff9e64', '#2ac3de'],
  ),
  light(
    'rose-pine-dawn',
    'Rosé Pine Dawn',
    {
      bg: '#faf4ed', surface: '#fffaf3', surface2: '#f2e9e1', border: '#dfdad9', text: '#575279',
      muted: '#797593', accent: '#d7827e', accentText: '#ffffff', success: '#286983', warning: '#ea9d34', danger: '#b4637a',
    },
    ['#d7827e', '#286983', '#907aa9', '#ea9d34', '#56949f', '#b4637a', '#797593', '#9893a5'],
  ),
  light(
    'solarized-light',
    'Solarized Light',
    {
      bg: '#fdf6e3', surface: '#eee8d5', surface2: '#e4ddc8', border: '#d3cbb7', text: '#073642',
      muted: '#657b83', accent: '#268bd2', accentText: '#ffffff', success: '#859900', warning: '#b58900', danger: '#dc322f',
    },
    ['#268bd2', '#859900', '#d33682', '#b58900', '#2aa198', '#cb4b16', '#6c71c4', '#dc322f'],
  ),
  dark(
    'github-dimmed',
    'GitHub Dark Dimmed',
    {
      bg: '#22272e', surface: '#2d333b', surface2: '#373e47', border: '#444c56', text: '#adbac7',
      muted: '#768390', accent: '#539bf5', accentText: '#ffffff', success: '#57ab5a', warning: '#c69026', danger: '#e5534b',
    },
    ['#539bf5', '#57ab5a', '#c69026', '#e5534b', '#986ee2', '#39c5cf', '#c96198', '#daaa3f'],
  ),
  dark(
    'one-dark-pro',
    'One Dark Pro',
    {
      bg: '#282c34', surface: '#21252b', surface2: '#2c313a', border: '#3e4451', text: '#abb2bf',
      muted: '#7f848e', accent: '#61afef', accentText: '#282c34', success: '#98c379', warning: '#e5c07b', danger: '#e06c75',
    },
    ['#61afef', '#98c379', '#c678dd', '#e5c07b', '#56b6c2', '#e06c75', '#d19a66', '#be5046'],
  ),
  dark(
    'monokai-pro',
    'Monokai Pro',
    {
      bg: '#2d2a2e', surface: '#221f22', surface2: '#403e41', border: '#5b595c', text: '#fcfcfa',
      muted: '#939293', accent: '#ffd866', accentText: '#2d2a2e', success: '#a9dc76', warning: '#fc9867', danger: '#ff6188',
    },
    ['#ffd866', '#a9dc76', '#78dce8', '#ab9df2', '#fc9867', '#ff6188', '#c1c0c0', '#727072'],
  ),
  dark(
    'gruvbox-dark',
    'Gruvbox Dark',
    {
      bg: '#282828', surface: '#1d2021', surface2: '#3c3836', border: '#504945', text: '#ebdbb2',
      muted: '#a89984', accent: '#fe8019', accentText: '#282828', success: '#b8bb26', warning: '#fabd2f', danger: '#fb4934',
    },
    ['#83a598', '#b8bb26', '#fabd2f', '#fb4934', '#d3869b', '#8ec07c', '#fe8019', '#928374'],
  ),
  dark(
    'everforest-dark',
    'Everforest Dark',
    {
      bg: '#2d353b', surface: '#272e33', surface2: '#343f44', border: '#475258', text: '#d3c6aa',
      muted: '#859289', accent: '#a7c080', accentText: '#2d353b', success: '#a7c080', warning: '#dbbc7f', danger: '#e67e80',
    },
    ['#a7c080', '#7fbbb3', '#dbbc7f', '#e69875', '#d699b6', '#83c092', '#e67e80', '#9da9a0'],
  ),
  dark(
    'kanagawa',
    'Kanagawa Wave',
    {
      bg: '#1f1f28', surface: '#16161d', surface2: '#2a2a37', border: '#363646', text: '#dcd7ba',
      muted: '#727169', accent: '#7e9cd8', accentText: '#1f1f28', success: '#98bb6c', warning: '#e6c384', danger: '#e46876',
    },
    ['#7e9cd8', '#98bb6c', '#957fb8', '#e6c384', '#7fb4ca', '#ffa066', '#d27e99', '#6a9589'],
  ),
  dark(
    'rose-pine',
    'Rosé Pine',
    {
      bg: '#191724', surface: '#1f1d2e', surface2: '#26233a', border: '#403d52', text: '#e0def4',
      muted: '#908caa', accent: '#c4a7e7', accentText: '#191724', success: '#9ccfd8', warning: '#f6c177', danger: '#eb6f92',
    },
    ['#c4a7e7', '#9ccfd8', '#ebbcba', '#f6c177', '#31748f', '#eb6f92', '#908caa', '#6e6a86'],
  ),
  dark(
    'ayu-mirage',
    'Ayu Mirage',
    {
      bg: '#1f2430', surface: '#191e2a', surface2: '#2a3040', border: '#363e52', text: '#cbccc6',
      muted: '#8a9199', accent: '#ffcc66', accentText: '#1f2430', success: '#bae67e', warning: '#ffa759', danger: '#f28779',
    },
    ['#ffcc66', '#bae67e', '#73d0ff', '#d4bfff', '#ffa759', '#95e6cb', '#f28779', '#5ccfe6'],
  ),
  dark(
    'palenight',
    'Material Palenight',
    {
      bg: '#292d3e', surface: '#202331', surface2: '#34324a', border: '#444267', text: '#a6accd',
      muted: '#717cb4', accent: '#c792ea', accentText: '#292d3e', success: '#c3e88d', warning: '#ffcb6b', danger: '#f07178',
    },
    ['#c792ea', '#c3e88d', '#82aaff', '#ffcb6b', '#89ddff', '#f78c6c', '#f07178', '#ff5370'],
  ),
  dark(
    'night-owl',
    'Night Owl',
    {
      bg: '#011627', surface: '#01111d', surface2: '#0b2942', border: '#1d3b53', text: '#d6deeb',
      muted: '#7e97ac', accent: '#82aaff', accentText: '#011627', success: '#addb67', warning: '#ecc48d', danger: '#ef5350',
    },
    ['#82aaff', '#addb67', '#c792ea', '#ecc48d', '#7fdbca', '#f78c6c', '#ef5350', '#ffcb8b'],
  ),
  dark(
    'solarized-dark',
    'Solarized Dark',
    {
      bg: '#002b36', surface: '#073642', surface2: '#0b4351', border: '#1a5260', text: '#93a1a1',
      muted: '#6c8389', accent: '#268bd2', accentText: '#fdf6e3', success: '#859900', warning: '#b58900', danger: '#dc322f',
    },
    ['#268bd2', '#859900', '#d33682', '#b58900', '#2aa198', '#cb4b16', '#6c71c4', '#dc322f'],
  ),
  dark(
    'synthwave-84',
    "SynthWave '84",
    {
      bg: '#262335', surface: '#241b2f', surface2: '#34294f', border: '#495495', text: '#f0eff1',
      muted: '#848bbd', accent: '#ff7edb', accentText: '#262335', success: '#72f1b8', warning: '#fede5d', danger: '#fe4450',
    },
    ['#ff7edb', '#72f1b8', '#36f9f6', '#fede5d', '#f97e72', '#fe4450', '#b893ce', '#03edf9'],
  ),
  dark(
    'cobalt2',
    'Cobalt2',
    {
      bg: '#193549', surface: '#15232d', surface2: '#1f4662', border: '#0d3a58', text: '#ffffff',
      muted: '#9fb4c6', accent: '#ffc600', accentText: '#193549', success: '#3ad900', warning: '#ff9d00', danger: '#ff628c',
    },
    ['#ffc600', '#3ad900', '#9effff', '#ff9d00', '#fb94ff', '#ff628c', '#0088ff', '#80ffbb'],
  ),
  dark(
    'horizon',
    'Horizon',
    {
      bg: '#1c1e26', surface: '#232530', surface2: '#2e303e', border: '#3d4052', text: '#d5d8da',
      muted: '#6c6f93', accent: '#e95678', accentText: '#1c1e26', success: '#29d398', warning: '#fab795', danger: '#f43e5c',
    },
    ['#e95678', '#29d398', '#fab795', '#26bbd9', '#ee64ac', '#59e1e3', '#fac29a', '#b877db'],
  ),
  dark(
    'oxocarbon',
    'Oxocarbon',
    {
      bg: '#161616', surface: '#262626', surface2: '#393939', border: '#525252', text: '#f2f4f8',
      muted: '#8d8d8d', accent: '#be95ff', accentText: '#161616', success: '#42be65', warning: '#ffab91', danger: '#ee5396',
    },
    ['#78a9ff', '#42be65', '#be95ff', '#ff7eb6', '#08bdba', '#3ddbd9', '#ee5396', '#82cfff'],
  ),
  light(
    'catppuccin-latte',
    'Catppuccin Latte',
    {
      bg: '#eff1f5', surface: '#e6e9ef', surface2: '#dce0e8', border: '#ccd0da', text: '#4c4f69',
      muted: '#6c6f85', accent: '#8839ef', accentText: '#eff1f5', success: '#40a02b', warning: '#df8e1d', danger: '#d20f39',
    },
    ['#8839ef', '#40a02b', '#ea76cb', '#04a5e5', '#fe640b', '#df8e1d', '#d20f39', '#1e66f5'],
  ),
  light(
    'gruvbox-light',
    'Gruvbox Light',
    {
      bg: '#fbf1c7', surface: '#f2e5bc', surface2: '#ebdbb2', border: '#d5c4a1', text: '#3c3836',
      muted: '#7c6f64', accent: '#af3a03', accentText: '#fbf1c7', success: '#79740e', warning: '#b57614', danger: '#9d0006',
    },
    ['#076678', '#79740e', '#b57614', '#9d0006', '#8f3f71', '#427b58', '#af3a03', '#928374'],
  ),
  light(
    'ayu-light',
    'Ayu Light',
    {
      bg: '#fcfcfc', surface: '#f3f4f5', surface2: '#e7eaed', border: '#d8dce1', text: '#5c6166',
      muted: '#8a9199', accent: '#fa8d3e', accentText: '#ffffff', success: '#6cbf43', warning: '#f2ae49', danger: '#e65050',
    },
    ['#399ee6', '#6cbf43', '#fa8d3e', '#a37acc', '#4cbf99', '#f2ae49', '#e65050', '#55b4d4'],
  ),
];
export function findTheme(id: string, custom: Theme[]): Theme {
  return custom.find((t) => t.id === id) ?? PRESETS.find((t) => t.id === id) ?? PRESETS[0];
}

/** Colors that fill large panels; they become translucent when a background image is shown. */
const PANEL_KEYS: ColorKey[] = ['bg', 'surface', 'surface2'];

export function applyTheme(theme: Theme, panelOpacity: number | null = null) {
  const root = document.documentElement;
  for (const key of COLOR_KEYS) {
    root.style.setProperty(`--${key}`, theme.colors[key]);
  }
  for (const key of PANEL_KEYS) {
    root.style.setProperty(`--${key}-solid`, theme.colors[key]);
    if (panelOpacity !== null && panelOpacity < 1) {
      const pct = Math.round(Math.min(1, key === 'surface2' ? panelOpacity + 0.1 : panelOpacity) * 100);
      root.style.setProperty(`--${key}`, `color-mix(in srgb, ${theme.colors[key]} ${pct}%, transparent)`);
    }
  }
  theme.lanes.forEach((c, i) => root.style.setProperty(`--lane-${i}`, c));
  root.style.colorScheme = theme.dark ? 'dark' : 'light';
}

export function isValidTheme(v: unknown): v is Theme {
  const t = v as Theme;
  return (
    !!t &&
    typeof t.name === 'string' &&
    typeof t.colors === 'object' &&
    COLOR_KEYS.every((k) => typeof t.colors[k] === 'string') &&
    Array.isArray(t.lanes) &&
    t.lanes.length > 0
  );
}
