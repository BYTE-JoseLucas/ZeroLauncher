import React, { createContext, useCallback, useContext, useMemo, useState } from "react";

export type Locale = "pt-BR" | "en-US";

export const LOCALE_STORAGE_KEY = "zl_locale";

export const MESSAGES = {
  "pt-BR": {
    "topbar.searchPlaceholder": "Buscar jogos... (/)",
    "topbar.clearSearch": "Limpar busca",
    "topbar.scan": "Escanear",
    "topbar.scanning": "Escaneando...",
    "topbar.scanTitle": "Escanear jogos nas pastas",
    "topbar.emulators": "Emuladores",
    "topbar.densityComfortable": "Confortável",
    "topbar.densityCompact": "Compacta",
    "topbar.densityLabel": "Densidade da lista",
    "topbar.columnsTitle": "Personalizar colunas visíveis",
    "topbar.platformFilters": "Filtros de plataforma",
    "topbar.allTab": "Todos",
    "list.colGame": "Jogo",
    "list.colPlatform": "Plataforma",
    "list.colEmulator": "Emulador",
    "list.colGenre": "Gênero",
    "list.colAchievements": "Conquistas",
    "list.colActivity": "Atividade",
    "list.colPlayTime": "Tempo Jogado",
    "list.colPlayCount": "Jogado",
    "list.colLastPlayed": "Última Vez",
    "list.colSize": "Tamanho",
    "list.colActions": "Ações",
    "list.play": "Jogar",
    "list.install": "Instalar",
    "list.addFavorite": "Adicionar aos favoritos",
    "list.removeFavorite": "Remover dos favoritos",
    "settings.title": "Configurações",
    "settings.languageTitle": "Idioma da Interface",
    "settings.languageDescription":
      "Escolha o idioma padrão do ZeroLauncher (aplicado imediatamente).",
    "emulators.title": "Gerenciador de Emuladores",
    "emulators.subtitle":
      "Catálogo Tier S, A e B com notas, resumo técnico e instalação portátil em 1 clique.",
    "emulators.close": "Fechar Gerenciador de Emuladores",
    "emulators.searchPlaceholder":
      "Pesquisar emulador, console ou extensão (ex.: Switch, PS2, .nsp)...",
    "emulators.clearSearch": "Limpar pesquisa",
    "emulators.sortLabel": "Ordenar emuladores",
    "emulators.sortRating": "Maior nota",
    "emulators.sortName": "Nome (A–Z)",
    "emulators.sortConsole": "Console (A–Z)",
    "emulators.checkUpdates": "Atualizações",
    "emulators.refresh": "Reverifique se BIOS, prod.keys e firmware já foram adicionados",
    "emulators.filterAll": "Todos",
    "emulators.filterInstalled": "Instalados",
    "emulators.filterNoBios": "Sem BIOS",
    "emulators.clearFilters": "Limpar filtros",
    "emulators.noResults": "Nenhum emulador encontrado com os filtros atuais.",
    "emulators.retroarchCoreBadge": "RetroArch Core",
    "emulators.installedBadge": "Instalado",
    "emulators.install": "Instalar",
    "emulators.installing": "Instalando...",
    "emulators.update": "Atualizar",
    "emulators.reinstall": "Reinstalar",
    "emulators.uninstall": "Desinstalar",
    "emulators.confirmUninstall": "Confirmar",
    "emulators.cancel": "Cancelar",
    "emulators.openEmulator": "Abrir Emulador",
    "emulators.repairSaves": "Reparar",
    "emulators.installedCountSuffix": "instalados",
    "ra.title": "Conquistas & Troféus (RetroAchievements)",
    "ra.connectedBadge": "Conectado",
    "ra.description":
      "Login 100% opcional e à parte. Troféus locais de PS3, PS4 e PS Vita funcionam offline mesmo sem conta.",
    "ra.connectTitle": "Conectar conta RetroAchievements (Opcional)",
    "ra.connectButton": "Conectar Conta",
    "ra.sync": "Sincronizar",
    "ra.applyEmulators": "Aplicar nos Emuladores",
    "ra.disconnect": "Desconectar",
    "ra.savePreferences": "Salvar Preferências",
    "ra.preferencesTitle": "Preferências de Conquistas",
    "ra.individualCoresTitle":
      "Cores RetroArch Individuais (SNES, GBA, NES, NDS, N64, Mega Drive)",
    "ra.coverageTitle":
      "Cobertura de Conquistas & Troféus (14 de 20 emuladores)",
    "ra.notInstalledShort": "Não inst.",
  },
  "en-US": {
    "topbar.searchPlaceholder": "Search games... (/)",
    "topbar.clearSearch": "Clear search",
    "topbar.scan": "Scan",
    "topbar.scanning": "Scanning...",
    "topbar.scanTitle": "Scan games in library folders",
    "topbar.emulators": "Emulators",
    "topbar.densityComfortable": "Comfortable",
    "topbar.densityCompact": "Compact",
    "topbar.densityLabel": "List density",
    "topbar.columnsTitle": "Customize visible columns",
    "topbar.platformFilters": "Platform filters",
    "topbar.allTab": "All",
    "list.colGame": "Game",
    "list.colPlatform": "Platform",
    "list.colEmulator": "Emulator",
    "list.colGenre": "Genre",
    "list.colAchievements": "Achievements",
    "list.colActivity": "Activity",
    "list.colPlayTime": "Play Time",
    "list.colPlayCount": "Played",
    "list.colLastPlayed": "Last Played",
    "list.colSize": "Size",
    "list.colActions": "Actions",
    "list.play": "Play",
    "list.install": "Install",
    "list.addFavorite": "Add to favorites",
    "list.removeFavorite": "Remove from favorites",
    "settings.title": "Settings",
    "settings.languageTitle": "Interface Language",
    "settings.languageDescription":
      "Choose ZeroLauncher display language (applied immediately).",
    "emulators.title": "Emulator Manager",
    "emulators.subtitle":
      "Tier S, A, and B catalog with ratings, technical notes, and 1-click portable install.",
    "emulators.close": "Close Emulator Manager",
    "emulators.searchPlaceholder":
      "Search emulator, console, or extension (e.g., Switch, PS2, .nsp)...",
    "emulators.clearSearch": "Clear search",
    "emulators.sortLabel": "Sort emulators",
    "emulators.sortName": "Name (A–Z)",
    "emulators.sortRating": "Top rated",
    "emulators.sortConsole": "Console (A–Z)",
    "emulators.checkUpdates": "Updates",
    "emulators.refresh": "Recheck whether BIOS, prod.keys, and firmware were added",
    "emulators.filterAll": "All",
    "emulators.filterInstalled": "Installed",
    "emulators.filterNoBios": "No BIOS",
    "emulators.clearFilters": "Clear filters",
    "emulators.noResults": "No emulators matched the current filters.",
    "emulators.retroarchCoreBadge": "RetroArch Core",
    "emulators.installedBadge": "Installed",
    "emulators.install": "Install",
    "emulators.installing": "Installing...",
    "emulators.update": "Update",
    "emulators.reinstall": "Reinstall",
    "emulators.uninstall": "Uninstall",
    "emulators.confirmUninstall": "Confirm",
    "emulators.cancel": "Cancel",
    "emulators.openEmulator": "Open Emulator",
    "emulators.repairSaves": "Repair",
    "emulators.installedCountSuffix": "installed",
    "ra.title": "Achievements & Trophies (RetroAchievements)",
    "ra.connectedBadge": "Connected",
    "ra.description":
      "100% optional separate login. Local PS3, PS4, and PS Vita trophies work offline without an account.",
    "ra.connectTitle": "Connect RetroAchievements account (Optional)",
    "ra.connectButton": "Connect Account",
    "ra.sync": "Sync",
    "ra.applyEmulators": "Apply to Emulators",
    "ra.disconnect": "Disconnect",
    "ra.savePreferences": "Save Preferences",
    "ra.preferencesTitle": "Achievement Preferences",
    "ra.individualCoresTitle":
      "Individual RetroArch Cores (SNES, GBA, NES, NDS, N64, Mega Drive)",
    "ra.coverageTitle":
      "Achievements & Trophies Coverage (14 of 20 emulators)",
    "ra.notInstalledShort": "Not inst.",
  },
} as const;

export type MessageKey = keyof (typeof MESSAGES)["pt-BR"];

export function readStoredLocale(): Locale {
  try {
    const raw = window.localStorage.getItem(LOCALE_STORAGE_KEY);
    if (raw === "en-US" || raw === "pt-BR") return raw;
  } catch {
    // ignore storage errors
  }
  return "pt-BR";
}

export function translate(locale: Locale, key: MessageKey): string {
  return MESSAGES[locale][key] ?? MESSAGES["pt-BR"][key];
}

interface I18nContextValue {
  locale: Locale;
  setLocale: (next: Locale) => void;
  t: (key: MessageKey) => string;
}

const I18nContext = createContext<I18nContextValue>({
  locale: "pt-BR",
  setLocale: () => {},
  t: (key) => MESSAGES["pt-BR"][key],
});

export const I18nProvider: React.FC<{
  initialLocale?: Locale;
  children: React.ReactNode;
}> = ({ initialLocale, children }) => {
  const [locale, setLocaleState] = useState<Locale>(
    () => initialLocale ?? readStoredLocale()
  );

  const setLocale = useCallback((next: Locale) => {
    setLocaleState(next);
    try {
      window.localStorage.setItem(LOCALE_STORAGE_KEY, next);
    } catch {
      // ignore storage errors
    }
  }, []);

  const t = useCallback(
    (key: MessageKey) => translate(locale, key),
    [locale]
  );

  const value = useMemo(
    () => ({ locale, setLocale, t }),
    [locale, setLocale, t]
  );

  return <I18nContext.Provider value={value}>{children}</I18nContext.Provider>;
};

export function useI18n(): I18nContextValue {
  return useContext(I18nContext);
}
