import { describe, expect, it } from "vitest";
import { fireEvent, render, screen } from "@testing-library/react";
import { I18nProvider, MESSAGES, translate, useI18n } from "@/i18n";

describe("i18n", () => {
  it("keeps full key parity between pt-BR and en-US dictionaries", () => {
    const ptKeys = Object.keys(MESSAGES["pt-BR"]).sort();
    const enKeys = Object.keys(MESSAGES["en-US"]).sort();
    expect(enKeys).toEqual(ptKeys);
    for (const key of ptKeys) {
      expect(translate("pt-BR", key as keyof (typeof MESSAGES)["pt-BR"]).length).toBeGreaterThan(0);
      expect(translate("en-US", key as keyof (typeof MESSAGES)["en-US"]).length).toBeGreaterThan(0);
    }
  });

  it("switches locale live via I18nProvider", () => {
    const Probe = () => {
      const { locale, setLocale, t } = useI18n();
      return (
        <div>
          <span data-testid="label">{t("list.colPlayTime")}</span>
          <span data-testid="locale">{locale}</span>
          <button type="button" onClick={() => setLocale("en-US")}>
            EN
          </button>
        </div>
      );
    };

    render(
      <I18nProvider initialLocale="pt-BR">
        <Probe />
      </I18nProvider>
    );

    expect(screen.getByTestId("label")).toHaveTextContent("Tempo Jogado");
    fireEvent.click(screen.getByText("EN"));
    expect(screen.getByTestId("locale")).toHaveTextContent("en-US");
    expect(screen.getByTestId("label")).toHaveTextContent("Play Time");
  });

  it("provides localized labels for EmulatorsDrawer and RetroAchievementsModal", () => {
    expect(translate("pt-BR", "emulators.title")).toBe("Gerenciador de Emuladores");
    expect(translate("en-US", "emulators.title")).toBe("Emulator Manager");
    expect(translate("pt-BR", "ra.title")).toBe("Conquistas & Troféus (RetroAchievements)");
    expect(translate("en-US", "ra.title")).toBe("Achievements & Trophies (RetroAchievements)");
  });
});
