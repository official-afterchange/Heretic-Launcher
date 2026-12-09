// ============================================================================
//  Fichier généré par Claude (Anthropic).
//  Commentaires détaillés ajoutés via Claude Code le 02/12/2026.
// ============================================================================

// Mini-système de traduction (i18n = « internationalisation »).
//
// - Les textes sont dans `src/lib/locales/<langue>.json` (fr.json, en.json…).
// - `t('ui.home.play')` renvoie le texte de la clé dans la langue courante.
// - Les variables s'écrivent `{{nom}}` dans le JSON : `t('cle', { nom: 'Steve' })`.
// - `{{app.xxx}}` est remplacé par la valeur `app.xxx` du même fichier (ex. le nom de l'appli).
// - La langue choisie est mémorisée dans le localStorage du navigateur.

/** Valeurs « feuilles » possibles dans un fichier de traduction. */
type TranslationValue = string | number | boolean | null | undefined;
/** Objet de traduction : des clés qui contiennent soit une valeur, soit un sous-objet. */
type TranslationObject = {
  [key: string]: TranslationValue | TranslationObject;
};

// `import.meta.glob` (fonction de Vite) importe d'un coup tous les fichiers correspondants.
// `eager: true` = chargés immédiatement ; `import: 'default'` = on récupère directement le contenu JSON.
// Résultat : { '../locales/fr.json': {...}, '../locales/en.json': {...}, ... }
const localeFiles = import.meta.glob<TranslationObject>('../locales/*.json', {
  eager: true,
  import: 'default',
});

/** Dictionnaires indexés par code de langue : { fr: {...}, en: {...} }. */
const dictionaries: Record<string, TranslationObject> = {};

// Transforme '../locales/fr.json' en 'fr'.
for (const path in localeFiles) {
  const lang = path.split('/').pop()?.replace('.json', '');
  if (lang) {
    dictionaries[lang] = localeFiles[path];
  }
}

/** Langue au démarrage : celle sauvegardée si elle existe, sinon le français. */
function getInitialLang(): string {
  if (typeof window !== 'undefined') {
    const saved = localStorage.getItem('app_lang');
    if (saved && dictionaries[saved]) return saved;
  }
  return 'fr';
}

/** Langue actuellement utilisée par `t()`. */
let currentLang: string = getInitialLang();

// Au chargement du module : applique la langue et le sens d'écriture à la balise <html>.
// (`typeof document !== 'undefined'` protège d'une exécution hors navigateur.)
if (typeof document !== 'undefined') {
  const dict = dictionaries[currentLang] || dictionaries['fr'] || {};
  document.documentElement.lang = currentLang;

  // Le fichier de langue peut préciser `app.dir` (« ltr » ou « rtl »).
  const appObj = dict.app;
  const appDir = appObj && typeof appObj === 'object' && 'dir' in appObj ? (appObj.dir as string) : undefined;

  // À défaut, l'arabe s'écrit de droite à gauche (rtl), les autres de gauche à droite (ltr).
  const direction = appDir || (currentLang === 'ar' ? 'rtl' : 'ltr');
  document.documentElement.dir = direction;
}

/**
 * Change la langue ET la mémorise (localStorage), puis prévient l'interface
 * via l'événement `languagechange` pour qu'elle se ré-affiche.
 */
export function setLanguage(lang: string) {
  if (dictionaries[lang]) {
    currentLang = lang;
    if (typeof document !== 'undefined') {
      const dict = dictionaries[lang];
      document.documentElement.lang = lang;

      const appObj = dict.app;
      const appDir = appObj && typeof appObj === 'object' && 'dir' in appObj ? (appObj.dir as string) : undefined;
      const direction = appDir || (lang === 'ar' ? 'rtl' : 'ltr');

      document.documentElement.dir = direction;
    }
    localStorage.setItem('app_lang', lang);

    window.dispatchEvent(new Event('languagechange'));
  }
}

/**
 * Applique une langue SANS la mémoriser dans le localStorage
 * (utilisé au démarrage pour appliquer la langue lue dans la config Rust).
 */
export function applyLanguage(lang: string) {
  if (!dictionaries[lang]) return;
  currentLang = lang;
  if (typeof document !== 'undefined') {
    const dict = dictionaries[lang];
    document.documentElement.lang = lang;

    const appObj = dict.app;
    const appDir = appObj && typeof appObj === 'object' && 'dir' in appObj ? (appObj.dir as string) : undefined;
    document.documentElement.dir = appDir || (lang === 'ar' ? 'rtl' : 'ltr');
  }
  if (typeof window !== 'undefined') window.dispatchEvent(new Event('languagechange'));
}

/** Renvoie le code de la langue courante. */
export function getLanguage(): string {
  return currentLang;
}

// Remplacement de 'any' par 'unknown' avec vérification de type sécurisée
/**
 * Lit une valeur imbriquée à partir d'un chemin pointé :
 * getNestedValue({ ui: { home: { play: 'Jouer' } } }, 'ui.home.play') → 'Jouer'.
 * Renvoie null si le chemin n'existe pas ou ne mène pas à un texte.
 */
function getNestedValue(obj: unknown, path: string): string | null {
  // `reduce` descend d'un niveau à chaque morceau du chemin.
  const result = path.split('.').reduce((prev, curr) => {
    if (prev && typeof prev === 'object' && curr in prev) {
      return (prev as Record<string, unknown>)[curr];
    }
    return null;
  }, obj);

  return typeof result === 'string' ? result : null;
}

/**
 * Fonction de traduction.
 * @param key  clé pointée, ex. 'ui.settings.title'
 * @param vars valeurs à insérer à la place des `{{variable}}`
 * @returns le texte traduit, ou la clé elle-même si elle est introuvable (et un avertissement en console)
 */
export function t(key: string, vars: Record<string, string | number> = {}): string {
  const dict = dictionaries[currentLang] || dictionaries['fr'] || {};
  let text = getNestedValue(dict, key);

  if (!text) {
    console.warn(`[i18n] Clé manquante : "${key}" pour la langue "${currentLang}"`);
    return key;
  }

  // Remplace chaque `{{ variable }}` (espaces tolérés) par sa valeur.
  // Le drapeau 'g' remplace toutes les occurrences.
  Object.entries(vars).forEach(([varKey, value]) => {
    text = text!.replace(new RegExp(`{{\\s*${varKey}\\s*}}`, 'g'), String(value));
  });

  // Remplace ensuite les `{{app.xxx}}` par les valeurs de la section `app` du dictionnaire.
  // ATTENTION : si `app.xxx` n'existe pas, le texte est remplacé par lui-même et la boucle
  // retrouve toujours la même correspondance → boucle infinie. Il faut donc que toute
  // référence `{{app.xxx}}` utilisée dans les traductions existe bien dans `app`.
  const appRegex = /{{\s*app\.([a-zA-Z0-9_]+)\s*}}/;
  let match = appRegex.exec(text);

  while (match) {
    const appKey = match[1];
    const appObj = dict.app;
    const appValue = appObj && typeof appObj === 'object' && appKey in appObj ? appObj[appKey] : undefined;

    const replacement = typeof appValue === 'string' ? appValue : `{{app.${appKey}}}`;
    text = text.replace(match[0], replacement);
    match = appRegex.exec(text);
  }

  return text;
}
