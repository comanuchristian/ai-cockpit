/**
 * Farbschemata. Jedes Schema hat eine helle und eine dunkle Variante.
 * Welche gerade gilt, entscheidet die Einstellung „Erscheinungsbild“
 * (System / Hell / Dunkel), siehe theme.ts.
 *
 * Neues Schema: Eintrag in THEMES ergänzen (auch in src-tauri/src/assistant_settings.rs). Die übrigen Oberflächenfarben
 * (Hover, Auswahl, Buttons …) leitet App.css per color-mix daraus ab.
 */

export type Scheme = "light" | "dark";

export interface ThemeVariant {
  bg: string; // Hintergrund Terminal und Arbeitsbereich
  panel: string; // mittlere Spalte, Kopfzeilen, Dialoge
  side: string; // Projektbaum
  line: string; // Trennlinien
  text: string;
  muted: string;
  accent: string; // Hauptbuttons, Auswahl, „arbeitet“
  onAccent: string; // Schrift auf Akzentfarbe
  green: string; // „wartet auf dich“
  orange: string; // „Rückfrage“
  red: string;
  /** 16 Terminalfarben: black red green yellow blue magenta cyan white, danach die hellen. */
  ansi: string[];
}

export interface ThemeFamily {
  id: string;
  name: string;
  light: ThemeVariant;
  dark: ThemeVariant;
}

export const DEFAULT_THEME = "comanu";

export const THEMES: ThemeFamily[] = [
  {
    id: "comanu",
    name: "comanu",
    light: {
      bg: "#FAF8F3", panel: "#F5F4F0", side: "#F0EDE5", line: "#E4E2DC",
      text: "#23231F", muted: "#6B6B68", accent: "#F0B328", onAccent: "#1C1C1A",
      green: "#3D8B37", orange: "#E0621B", red: "#C0392B",
      ansi: [
        "#1C1C1A", "#C0392B", "#3D8B37", "#B07D0F", "#2F6FB0", "#8E44AD", "#1F8A8A", "#B9B6AE",
        "#6B6B68", "#D9473A", "#4FA348", "#D99A12", "#4A87C8", "#A55BC4", "#2BA3A3", "#E6E3DC",
      ],
    },
    dark: {
      bg: "#1C1C1A", panel: "#252523", side: "#20201E", line: "#353430",
      text: "#F3F2EE", muted: "#A9A8A2", accent: "#F0B328", onAccent: "#1C1C1A",
      green: "#6CC070", orange: "#FF7A3D", red: "#E5534B",
      ansi: [
        "#262624", "#E5534B", "#8FBF5A", "#F0B328", "#6FA8DC", "#C38FD8", "#6CC5C0", "#E6E3DC",
        "#64645F", "#FF6F66", "#A8D672", "#F7D06B", "#8EC0EC", "#D7A8E8", "#8ADCD6", "#FFFFFF",
      ],
    },
  },
  {
    id: "github",
    name: "GitHub",
    light: {
      bg: "#FFFFFF", panel: "#F6F8FA", side: "#F6F8FA", line: "#D0D7DE",
      text: "#1F2328", muted: "#656D76", accent: "#0969DA", onAccent: "#FFFFFF",
      green: "#1A7F37", orange: "#BC4C00", red: "#D1242F",
      ansi: [
        "#24292F", "#CF222E", "#116329", "#4D2D00", "#0969DA", "#8250DF", "#1B7C83", "#6E7781",
        "#57606A", "#A40E26", "#1A7F37", "#633C01", "#218BFF", "#A475F9", "#3192AA", "#8C959F",
      ],
    },
    dark: {
      bg: "#0D1117", panel: "#161B22", side: "#010409", line: "#30363D",
      text: "#E6EDF3", muted: "#7D8590", accent: "#2F81F7", onAccent: "#FFFFFF",
      green: "#3FB950", orange: "#D29922", red: "#F85149",
      ansi: [
        "#484F58", "#FF7B72", "#3FB950", "#D29922", "#58A6FF", "#BC8CFF", "#39C5CF", "#B1BAC4",
        "#6E7681", "#FFA198", "#56D364", "#E3B341", "#79C0FF", "#D2A8FF", "#56D4DD", "#FFFFFF",
      ],
    },
  },
  {
    id: "solarized",
    name: "Solarized",
    light: {
      bg: "#FDF6E3", panel: "#EEE8D5", side: "#F5EFDC", line: "#DDD6C1",
      text: "#586E75", muted: "#93A1A1", accent: "#268BD2", onAccent: "#FDF6E3",
      green: "#859900", orange: "#CB4B16", red: "#DC322F",
      ansi: [
        "#073642", "#DC322F", "#859900", "#B58900", "#268BD2", "#D33682", "#2AA198", "#EEE8D5",
        "#002B36", "#CB4B16", "#586E75", "#657B83", "#839496", "#6C71C4", "#93A1A1", "#FDF6E3",
      ],
    },
    dark: {
      bg: "#002B36", panel: "#073642", side: "#00252F", line: "#124452",
      text: "#93A1A1", muted: "#657B83", accent: "#268BD2", onAccent: "#FDF6E3",
      green: "#859900", orange: "#CB4B16", red: "#DC322F",
      ansi: [
        "#073642", "#DC322F", "#859900", "#B58900", "#268BD2", "#D33682", "#2AA198", "#EEE8D5",
        "#002B36", "#CB4B16", "#586E75", "#657B83", "#839496", "#6C71C4", "#93A1A1", "#FDF6E3",
      ],
    },
  },
  {
    id: "catppuccin",
    name: "Catppuccin",
    light: {
      bg: "#EFF1F5", panel: "#E6E9EF", side: "#DCE0E8", line: "#CCD0DA",
      text: "#4C4F69", muted: "#6C6F85", accent: "#8839EF", onAccent: "#EFF1F5",
      green: "#40A02B", orange: "#FE640B", red: "#D20F39",
      ansi: [
        "#5C5F77", "#D20F39", "#40A02B", "#DF8E1D", "#1E66F5", "#EA76CB", "#179299", "#ACB0BE",
        "#6C6F85", "#D20F39", "#40A02B", "#DF8E1D", "#1E66F5", "#EA76CB", "#179299", "#BCC0CC",
      ],
    },
    dark: {
      bg: "#1E1E2E", panel: "#181825", side: "#11111B", line: "#313244",
      text: "#CDD6F4", muted: "#A6ADC8", accent: "#CBA6F7", onAccent: "#1E1E2E",
      green: "#A6E3A1", orange: "#FAB387", red: "#F38BA8",
      ansi: [
        "#45475A", "#F38BA8", "#A6E3A1", "#F9E2AF", "#89B4FA", "#F5C2E7", "#94E2D5", "#BAC2DE",
        "#585B70", "#F38BA8", "#A6E3A1", "#F9E2AF", "#89B4FA", "#F5C2E7", "#94E2D5", "#A6ADC8",
      ],
    },
  },
  {
    id: "tokyo-night",
    name: "Tokyo Night",
    light: {
      bg: "#E1E2E7", panel: "#D5D6DB", side: "#D0D5E3", line: "#C4C8DA",
      text: "#3760BF", muted: "#6172B0", accent: "#2E7DE9", onAccent: "#FFFFFF",
      green: "#587539", orange: "#B15C00", red: "#F52A65",
      ansi: [
        "#B4B5B9", "#F52A65", "#587539", "#8C6C3E", "#2E7DE9", "#9854F1", "#007197", "#6172B0",
        "#A1A6C5", "#F52A65", "#587539", "#8C6C3E", "#2E7DE9", "#9854F1", "#007197", "#3760BF",
      ],
    },
    dark: {
      bg: "#1A1B26", panel: "#16161E", side: "#13131A", line: "#292E42",
      text: "#C0CAF5", muted: "#7982A9", accent: "#7AA2F7", onAccent: "#1A1B26",
      green: "#9ECE6A", orange: "#FF9E64", red: "#F7768E",
      ansi: [
        "#15161E", "#F7768E", "#9ECE6A", "#E0AF68", "#7AA2F7", "#BB9AF7", "#7DCFFF", "#A9B1D6",
        "#414868", "#F7768E", "#9ECE6A", "#E0AF68", "#7AA2F7", "#BB9AF7", "#7DCFFF", "#C0CAF5",
      ],
    },
  },
  {
    id: "gruvbox",
    name: "Gruvbox",
    light: {
      bg: "#FBF1C7", panel: "#F2E5BC", side: "#F9F5D7", line: "#E0D0A4",
      text: "#3C3836", muted: "#7C6F64", accent: "#076678", onAccent: "#FBF1C7",
      green: "#79740E", orange: "#AF3A03", red: "#9D0006",
      ansi: [
        "#FBF1C7", "#CC241D", "#98971A", "#D79921", "#458588", "#B16286", "#689D6A", "#7C6F64",
        "#928374", "#9D0006", "#79740E", "#B57614", "#076678", "#8F3F71", "#427B58", "#3C3836",
      ],
    },
    dark: {
      bg: "#282828", panel: "#32302F", side: "#1D2021", line: "#3C3836",
      text: "#EBDBB2", muted: "#A89984", accent: "#83A598", onAccent: "#1D2021",
      green: "#B8BB26", orange: "#FE8019", red: "#FB4934",
      ansi: [
        "#282828", "#CC241D", "#98971A", "#D79921", "#458588", "#B16286", "#689D6A", "#A89984",
        "#928374", "#FB4934", "#B8BB26", "#FABD2F", "#83A598", "#D3869B", "#8EC07C", "#EBDBB2",
      ],
    },
  },
  {
    id: "rose-pine",
    name: "Rosé Pine",
    light: {
      bg: "#FAF4ED", panel: "#FFFAF3", side: "#F2E9E1", line: "#DFDAD9",
      text: "#575279", muted: "#797593", accent: "#907AA9", onAccent: "#FAF4ED",
      green: "#286983", orange: "#EA9D34", red: "#B4637A",
      ansi: [
        "#F2E9E1", "#B4637A", "#286983", "#EA9D34", "#56949F", "#907AA9", "#D7827E", "#575279",
        "#9893A5", "#B4637A", "#286983", "#EA9D34", "#56949F", "#907AA9", "#D7827E", "#575279",
      ],
    },
    dark: {
      bg: "#191724", panel: "#1F1D2E", side: "#16141F", line: "#26233A",
      text: "#E0DEF4", muted: "#908CAA", accent: "#C4A7E7", onAccent: "#191724",
      green: "#9CCFD8", orange: "#F6C177", red: "#EB6F92",
      ansi: [
        "#26233A", "#EB6F92", "#31748F", "#F6C177", "#9CCFD8", "#C4A7E7", "#EBBCBA", "#E0DEF4",
        "#6E6A86", "#EB6F92", "#31748F", "#F6C177", "#9CCFD8", "#C4A7E7", "#EBBCBA", "#E0DEF4",
      ],
    },
  },
  {
    id: "nord",
    name: "Nord",
    light: {
      bg: "#ECEFF4", panel: "#E5E9F0", side: "#E5E9F0", line: "#D8DEE9",
      text: "#2E3440", muted: "#616E88", accent: "#5E81AC", onAccent: "#ECEFF4",
      green: "#5F8A3C", orange: "#C5714F", red: "#BF616A",
      ansi: [
        "#3B4252", "#BF616A", "#5F8A3C", "#B58A2F", "#5E81AC", "#9A6F94", "#4C8B97", "#AEB3BB",
        "#4C566A", "#BF616A", "#6E9A4A", "#C4993C", "#81A1C1", "#B48EAD", "#5E9CA8", "#D8DEE9",
      ],
    },
    dark: {
      bg: "#2E3440", panel: "#3B4252", side: "#2A303B", line: "#434C5E",
      text: "#ECEFF4", muted: "#8A93A6", accent: "#88C0D0", onAccent: "#2E3440",
      green: "#A3BE8C", orange: "#D08770", red: "#BF616A",
      ansi: [
        "#3B4252", "#BF616A", "#A3BE8C", "#EBCB8B", "#81A1C1", "#B48EAD", "#88C0D0", "#E5E9F0",
        "#4C566A", "#BF616A", "#A3BE8C", "#EBCB8B", "#81A1C1", "#B48EAD", "#8FBCBB", "#ECEFF4",
      ],
    },
  },
  {
    id: "one",
    name: "One",
    light: {
      bg: "#FAFAFA", panel: "#F0F0F1", side: "#EAEAEB", line: "#DBDBDC",
      text: "#383A42", muted: "#696C77", accent: "#4078F2", onAccent: "#FFFFFF",
      green: "#50A14F", orange: "#C18401", red: "#E45649",
      ansi: [
        "#383A42", "#E45649", "#50A14F", "#C18401", "#4078F2", "#A626A4", "#0184BC", "#A0A1A7",
        "#4F525E", "#E06C75", "#50A14F", "#986801", "#61AFEF", "#C678DD", "#56B6C2", "#D3D3D3",
      ],
    },
    dark: {
      bg: "#282C34", panel: "#21252B", side: "#1E2227", line: "#3A3F4B",
      text: "#ABB2BF", muted: "#7F848E", accent: "#61AFEF", onAccent: "#282C34",
      green: "#98C379", orange: "#D19A66", red: "#E06C75",
      ansi: [
        "#3F4451", "#E06C75", "#98C379", "#E5C07B", "#61AFEF", "#C678DD", "#56B6C2", "#D7DAE0",
        "#4F5666", "#FF7B86", "#B1E18B", "#EFCA84", "#67CDFF", "#E48AFF", "#63D4E0", "#FFFFFF",
      ],
    },
  },
  {
    id: "dracula",
    name: "Dracula",
    light: {
      bg: "#FFFBEB", panel: "#F5F1E1", side: "#EFEBDB", line: "#DEDACB",
      text: "#1F1F1F", muted: "#635D97", accent: "#644AC9", onAccent: "#FFFBEB",
      green: "#14710A", orange: "#A34D14", red: "#CB3A2A",
      ansi: [
        "#1F1F1F", "#CB3A2A", "#14710A", "#846E15", "#644AC9", "#A3144D", "#036A96", "#CFCFDE",
        "#635D97", "#D74C3D", "#198D0C", "#9E841A", "#7862D0", "#BF185A", "#047FB4", "#F5F1E1",
      ],
    },
    dark: {
      bg: "#282A36", panel: "#21222C", side: "#191A21", line: "#44475A",
      text: "#F8F8F2", muted: "#8A93C4", accent: "#BD93F9", onAccent: "#282A36",
      green: "#50FA7B", orange: "#FFB86C", red: "#FF5555",
      ansi: [
        "#21222C", "#FF5555", "#50FA7B", "#F1FA8C", "#BD93F9", "#FF79C6", "#8BE9FD", "#F8F8F2",
        "#6272A4", "#FF6E6E", "#69FF94", "#FFFFA5", "#D6ACFF", "#FF92DF", "#A4FFFF", "#FFFFFF",
      ],
    },
  },
];

export function findTheme(id: string): ThemeFamily {
  return THEMES.find((t) => t.id === id) ?? THEMES.find((t) => t.id === DEFAULT_THEME)!;
}
