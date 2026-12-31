// Was es in den Einstellungen gibt. Aus derselben Liste entstehen die Bereiche links, die Überschriften
// und die Suche. `words` sind Texte, die zusätzlich gefunden werden sollen.
import { MESSAGES, type MessageKey } from '../../i18n';
import { ACCENT_PRESETS } from '../../theme/accent';
import { BUILTIN_THEMES } from '../../theme/themes';
import type { SettingsIconName } from './SettingsIcon';

interface SectionInfo {
  icon: SettingsIconName;
  title: MessageKey;
  hint: MessageKey;
  words: readonly MessageKey[];
}

export const SECTIONS = {
  language: { icon: 'globe', title: 'settings.language', hint: 'settings.languageHint', words: [] },
  accent: {
    icon: 'drop',
    title: 'settings.accent',
    hint: 'settings.accentHint',
    words: ['settings.accentTheme', 'settings.accentCustom', 'picker.title', ...ACCENT_PRESETS.map((p) => p.name)],
  },
  behavior: {
    icon: 'sliders',
    title: 'settings.behavior',
    hint: 'settings.behaviorIntro',
    words: [
      'settings.autoUpdate',
      'settings.autoUpdateHint',
      'settings.updateNotice',
      'settings.updateNoticeHint',
      'settings.updateCheck',
      'update.checkNow',
      'settings.gameStart',
      'settings.behavior.keepOpen',
      'settings.behavior.minimize',
      'settings.behavior.tray',
      'settings.behaviorHint',
    ],
  },
  downloads: {
    icon: 'download',
    title: 'settings.downloads',
    hint: 'settings.downloadsHint',
    words: ['settings.parallel', 'settings.parallelHint', 'settings.speedLimit', 'settings.speedLimitHint'],
  },
  theme: { icon: 'brush', title: 'settings.theme', hint: 'settings.themeHint', words: ['theme.system', 'settings.accentReset'] },
  look: {
    icon: 'monitor',
    title: 'settings.look',
    hint: 'settings.lookHint',
    words: ['settings.font', 'settings.fontHint', 'settings.font.pixel', 'settings.font.system', 'settings.font.mono', 'settings.font.own', 'settings.background', 'settings.backgroundPick', 'settings.effect', 'settings.effect.none', 'settings.effect.sparks', 'settings.effect.snow', 'settings.figureMoves', 'settings.sidebarLabels'],
  },
  accessibility: {
    icon: 'person',
    title: 'settings.accessibility',
    hint: 'settings.accessibilityHint',
    words: ['settings.highContrast', 'settings.highContrastHint', 'settings.reducedMotion', 'settings.reducedMotionHint', 'settings.fontScale', 'settings.fontScaleHint'],
  },
  java: { icon: 'cup', title: 'java.title', hint: 'java.intro', words: ['java.installed', 'java.detected', 'java.rescan', 'java.check'] },
  versions: { icon: 'download', title: 'versions.title', hint: 'versions.hint', words: ['versions.choose', 'versions.snapshots', 'versions.old', 'versions.install'] },
  storage: {
    icon: 'drive',
    title: 'storage.title',
    hint: 'storage.hint',
    words: ['storage.clearCache', 'storage.emptyTrash', 'storage.versions', 'storage.libraries', 'storage.assets', 'storage.instances', 'storage.logs'],
  },
  about: { icon: 'info', title: 'settings.about', hint: 'settings.aboutHint', words: ['settings.version', 'tutorial.again'] },
  licenses: { icon: 'page', title: 'settings.licensesTitle', hint: 'settings.licensesHint', words: ['settings.licenses'] },
} as const satisfies Record<string, SectionInfo>;

export type SectionId = keyof typeof SECTIONS;

export const CATEGORIES = [
  { id: 'general', icon: 'gear', title: 'settings.cat.general', sections: ['language', 'accent', 'behavior', 'downloads'] },
  { id: 'design', icon: 'brush', title: 'settings.cat.design', sections: ['theme', 'look', 'accessibility'] },
  { id: 'java', icon: 'cup', title: 'settings.cat.java', sections: ['java', 'versions'] },
  { id: 'storage', icon: 'drive', title: 'storage.title', sections: ['storage'] },
  { id: 'about', icon: 'info', title: 'settings.cat.about', sections: ['about', 'licenses'] },
] as const satisfies readonly { id: string; icon: SettingsIconName; title: MessageKey; sections: readonly SectionId[] }[];

export type CategoryId = (typeof CATEGORIES)[number]['id'];

export const sectionElementId = (id: SectionId) => `settings-${id}`;

/** „Größe“, „große“ und „GROSSE“ sollen dasselbe finden. */
const plain = (text: string) =>
  text
    .toLowerCase()
    .normalize('NFD')
    .replace(/\p{M}/gu, '')
    .replaceAll('ß', 'ss');

/** Namen, die nicht aus den Übersetzungen kommen. */
const NAMES: Partial<Record<SectionId, string[]>> = {
  language: ['Deutsch', 'German', 'English', 'Englisch'],
  theme: Object.values(BUILTIN_THEMES).flatMap((theme) => [theme.name.de, theme.name.en]),
};

/** Alles, worin gesucht wird, in beiden Sprachen: Wer „language“ tippt, findet auch „Sprache“. */
const TEXTS: [SectionId, string][] = CATEGORIES.flatMap((category) =>
  category.sections.map((id): [SectionId, string] => {
    const { title, hint, words } = SECTIONS[id];
    const texts = [category.title, title, hint, ...words].flatMap((key) => [MESSAGES.de[key], MESSAGES.en[key]]);
    return [id, plain([...texts, ...(NAMES[id] ?? [])].join('\n'))];
  }),
);

/** Abschnitte, in denen jedes Wort der Suche vorkommt. */
export function findSections(query: string): SectionId[] {
  const words = plain(query).split(/\s+/).filter(Boolean);
  return words.length === 0 ? [] : TEXTS.filter(([, text]) => words.every((w) => text.includes(w))).map(([id]) => id);
}
