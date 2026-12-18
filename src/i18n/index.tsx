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
