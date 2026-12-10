// ============================================================================
//  Fichier généré par Claude (Anthropic).
//  Commentaires détaillés ajoutés via Claude Code le 02/12/2026.
//  Refonte au style de Heretic IDP via Claude Code le 09/12/2026.
// ============================================================================

// Page « Infos » (route /info) : présentation du développeur et du projet.
// Tous les textes viennent des fichiers de traduction via `t('clé')`.

import { t } from '../lib/i18n';
import './info.css';

export default function Info() {
  return (
    <div id="info">
      {/* En-tête : le nom du développeur en grand (Didone), son rôle dans la quatrième colonne. */}
      <header className="masthead">
        <h1 className="title">{t('ui.info.header.name')}</h1>
        <div className="masthead-side">
          <p className="small-caps">{t('ui.info.header.role')}</p>
        </div>
      </header>

      <div className="section-head">
        <h2>{t('ui.info.content.overview')}</h2>
      </div>

      <div className="about">
        {/* Gauche : avatar en noir et blanc (la couleur revient au survol), puis les liens. */}
        <div className="about-figure">
          <img src="./assets/img/afterchange.jpg" alt="" />
          {/* Liens sociaux (href="#" = pas encore renseignés). */}
          <p className="social-links">
            <a href="https://discord.com/users/655463596393889792" target="_blank" rel="noreferrer">Discord</a>
            <a href="https://github.com/official-afterchange" target="_blank" rel="noreferrer">GitHub</a>
          </p>
        </div>

        {/* Droite : description, technologies, puis version et type de build en grands chiffres. */}
        <div className="about-body">
          <p className="lede">{t('ui.info.content.description')}</p>
          <p>{t('ui.info.content.stack')}</p>

          <dl className="stats">
            <div>
              <dt className="small-caps">{t('ui.info.version.title')}</dt>
              <dd>{t('ui.info.version.value')}</dd>
            </div>
            <div>
              <dt className="small-caps">{t('ui.info.version.build_label')}</dt>
              <dd>{t('ui.info.version.build_value')}</dd>
            </div>
          </dl>
        </div>
      </div>
    </div>
  );
}
