// ============================================================================
//  Fichier généré par Claude (Anthropic) via Claude Code le 09/12/2026.
// ============================================================================

// Animation « il s'ennuie » du joueur 3D (librairie skin3d), avec des bras pliés au coude
// (les bras sont coupés en deux par bendyArms.ts).
//
// Pour éviter l'effet « robot qui joue une boucle », l'animation suit quelques principes classiques
// (ceux qu'on retrouve dans les packs d'animations fluides de Minecraft) :
// 1. On ne pose pas les membres directement. On calcule une POSE CIBLE, puis, en trois couches :
//    a. la cible elle-même glisse vers sa nouvelle valeur au lieu de sauter (départs en douceur) ;
//    b. chaque articulation suit cette cible avec un ressort souple et bien amorti (pas de rebond),
//       avec sa propre inertie (la tête un peu plus vive, le corps et les jambes plus lents) ;
//    c. les mouvements rapides et réguliers (hochement de tête en musique, main qui s'agite) sont des
//       sinus, déjà fluides par nature : on les ajoute par-dessus, sans passer par les ressorts.
// 2. Rien ne tourne en boucle visible : le regard se pose sur un point, y reste quelques secondes, puis
//    saute vers un autre point tiré au hasard ; le poids passe d'une jambe à l'autre à des moments
//    irréguliers ; la respiration et les petits mouvements utilisent des sommes de sinus de périodes
//    sans rapport entre elles (elles ne se répètent jamais à l'identique).
// 3. Le corps accompagne les gestes : il se penche quand il fait coucou, les épaules montent quand il
//    bâille, les épaules suivent la musique.
//
// Gestes, de temps en temps : coucou (le premier dès l'ouverture), musique (petits coups de tête en
// rythme), bâillement (la main devant la bouche).
//
// Rappels sur le modèle de skin3d :
// - chaque membre (tête, corps, bras, jambes) pivote autour de son articulation
//   (cou, épaule, hanche) via `rotation.x / .y / .z`, en radians ;
// - le joueur regarde vers +z ; un membre au repos pointe vers le bas (−y) ;
// - l'ordre des rotations est X puis Y puis Z (appliquées à l'envers : d'abord Z, puis Y, puis X).
// `progress` est le temps écoulé en secondes depuis le début de l'animation, `delta` le temps écoulé
// depuis l'image précédente.

import { FunctionAnimation } from 'skin3d';

/**
 * Un membre du joueur, réduit à ce qu'on utilise ici. Les membres de skin3d sont des objets three.js,
 * mais les définitions de types de three.js ne sont pas installées dans le projet : TypeScript ne voit
 * donc pas leur propriété `rotation`. On la décrit nous-mêmes.
 */
type Part = { rotation: { x: number; y: number; z: number }; userData: { elbow?: Part } };
type Skin = Record<'head' | 'body' | 'leftArm' | 'rightArm' | 'leftLeg' | 'rightLeg', Part>;

/**
 * Rotation du joueur entier autour de l'axe vertical (vu de trois quarts) : doit être la même que
 * START_ANGLE dans skinviewer.tsx. Sert à tourner la tête vers la caméra pendant le coucou.
 */
export const START_ANGLE = 0.45;

/** Inclinaison de repos des bras (la même que l'animation d'attente de skin3d). */
const ARM_REST_Z = Math.PI * 0.02;

// ---------------------------------------------------------------------------
// Calendrier des gestes
// ---------------------------------------------------------------------------

/** Premier geste (un coucou de bienvenue) à 2 s, puis un geste par période de 12 s, décalé de 0 à 3 s. */
const FIRST_EVENT = 2;
const EVENT_PERIOD = 12;
const EVENT_JITTER = 3;
/** Répartition des gestes tirés au sort : 30 % de coucous, 30 % de musique, le reste en bâillements. */
const WAVE_SHARE = 0.3;
const GROOVE_SHARE = 0.3;

// --- Bâillement : phases (s), monter la main, rester, redescendre ---
const YAWN_UP = 0.8;
const YAWN_HOLD_END = 2.6;
const YAWN_END = 3.7;
/**
 * Pose « main devant la bouche » du bras droit, coupé en deux au coude (voir bendyArms.ts).
 * Angles trouvés par calcul (cinématique inverse) : avec ces valeurs, la main arrive en
 * (−1, 1.3, 6.3), juste devant la bouche, et le coude se replie devant la poitrine.
 */
const YAWN_ARM_X = -1.1;
const YAWN_ARM_Z = 0.95;
const YAWN_ELBOW_X = -1.3;
/** Tête légèrement en arrière pendant le bâillement (x négatif = visage vers le haut). */
const YAWN_HEAD_X = -0.18;

// --- Coucou : phases (s), lever le bras, l'agiter, le baisser ---
const WAVE_UP = 0.55;
const WAVE_HOLD_END = 2.2;
const WAVE_END = 2.9;
/**
 * Le haut du bras droit s'écarte presque à l'horizontale (z ≈ −1.6) et un peu vers l'avant (x positif),
 * l'avant-bras se dresse à la verticale (coude z ≈ −π/2) : la main est à hauteur des yeux, à côté de
 * la tête, et s'agite en faisant pivoter l'avant-bras au coude.
 */
const WAVE_ARM_Z = -1.6;
const WAVE_ARM_X = 0.25;
const WAVE_ELBOW_Z = -1.57;
/** Amplitude (radians, au coude) et vitesse (radians/s) du balancement de la main, ajouté par-dessus. */
const WAVE_SWING = 0.3;
const WAVE_SPEED = 8;

// --- Il s'ambiance : phases (s), entrer dans le rythme, hocher la tête, s'arrêter ---
const GROOVE_IN = 0.6;
const GROOVE_HOLD_END = 5.4;
const GROOVE_END = 6.2;
/** Tempo de la « musique » : 110 battements par minute, soit un temps toutes les ~0,55 s. */
const GROOVE_BEAT = 60 / 110;
/**
 * Hochement de tête (radians) : la tête descend sur chaque temps et remonte entre deux temps, en une
 * courbe arrondie (pas un coup sec) ; elle se balance aussi d'un côté à l'autre toutes les deux mesures.
 */
const GROOVE_NOD = 0.11;
const GROOVE_SWAY = 0.05;

type Gesture = { kind: 'none' | 'yawn' | 'wave' | 'groove'; k: number; local: number };

/** Les premiers gestes, dans l'ordre (ensuite, tirage au sort). */
const OPENING: Gesture['kind'][] = ['wave', 'groove', 'yawn'];

// ---------------------------------------------------------------------------
// Outils
// ---------------------------------------------------------------------------

/** Nombre pseudo-aléatoire stable entre 0 et 1 pour l'entier n (le même à chaque fois). */
function random(n: number): number {
  const x = Math.sin(n * 12.9898 + 78.233) * 43758.5453;
  return x - Math.floor(x);
}

/** Courbe douce entre 0 et 1 (accélère puis ralentit). */
function smooth(x: number): number {
  const c = Math.min(1, Math.max(0, x));
  return c * c * (3 - 2 * c);
}

const lerp = (a: number, b: number, k: number) => a + (b - a) * k;

/** « Bruit » doux entre −1 et 1 : somme de sinus de périodes sans rapport, qui ne se répète jamais. */
function wobble(t: number, seed: number): number {
  return (Math.sin(t * 1.0 + seed) * 0.5 + Math.sin(t * 2.31 + seed * 1.7) * 0.3 + Math.sin(t * 4.17 + seed * 2.9) * 0.2);
}

/** Enveloppe d'un geste : monte de 0 à 1, reste à 1, redescend à 0. */
function envelope(local: number, up: number, holdEnd: number, end: number): number {
  if (local < up) return smooth(local / up);
  if (local < holdEnd) return 1;
  return 1 - smooth((local - holdEnd) / (end - holdEnd));
}

/** Geste en cours au temps t : `k` = intensité (0 à 1), `local` = temps depuis le début du geste. */
function gestureAt(t: number): Gesture {
  if (t < FIRST_EVENT) return { kind: 'none', k: 0, local: -1 };
  const n = Math.floor((t - FIRST_EVENT) / EVENT_PERIOD);
  // Les trois premiers gestes montrent tout (coucou, musique, bâillement) ; ensuite, tirage au sort.
  const start = FIRST_EVENT + n * EVENT_PERIOD + (n === 0 ? 0 : EVENT_JITTER * random(n));
  const r = random(n * 7 + 3);
  const kind: Gesture['kind'] = n < OPENING.length
    ? OPENING[n]
    : r < WAVE_SHARE ? 'wave' : r < WAVE_SHARE + GROOVE_SHARE ? 'groove' : 'yawn';
  const local = t - start;
  const end = kind === 'wave' ? WAVE_END : kind === 'groove' ? GROOVE_END : YAWN_END;
  if (local < 0 || local > end) return { kind: 'none', k: 0, local: -1 };
  const k = kind === 'wave'
    ? envelope(local, WAVE_UP, WAVE_HOLD_END, WAVE_END)
    : kind === 'groove'
      ? envelope(local, GROOVE_IN, GROOVE_HOLD_END, GROOVE_END)
      : envelope(local, YAWN_UP, YAWN_HOLD_END, YAWN_END);
  return { kind, k, local };
}

// ---------------------------------------------------------------------------
// Ressorts : chaque articulation suit sa cible avec de l'inertie
// ---------------------------------------------------------------------------

/**
 * Un ressort amorti sur une valeur. `omega` = raideur (plus c'est grand, plus il suit vite),
 * `zeta` = amortissement (1 = s'arrête pile sur la cible sans rebondir).
 * `goal` est la cible lissée : elle glisse vers la vraie cible (vitesse GOAL_GLIDE) au lieu de sauter,
 * ce qui évite le départ brusque d'un mouvement quand la cible change d'un coup.
 */
type Spring = { value: number; speed: number; goal: number; omega: number; zeta: number };

/** Vitesse à laquelle les cibles glissent vers leur nouvelle valeur (par seconde). */
const GOAL_GLIDE = 3.5;

function spring(omega: number, zeta: number): Spring {
  return { value: 0, speed: 0, goal: 0, omega, zeta };
}

/** Avance le ressort de `dt` secondes vers `target` et renvoie sa nouvelle valeur. */
function follow(s: Spring, target: number, dt: number): number {
  s.goal += (target - s.goal) * (1 - Math.exp(-GOAL_GLIDE * dt));
  const accel = s.omega * s.omega * (s.goal - s.value) - 2 * s.zeta * s.omega * s.speed;
  s.speed += accel * dt;
  s.value += s.speed * dt;
  return s.value;
}

/** Une articulation à trois axes, avec la même inertie sur chaque axe. */
function joint(omega: number, zeta: number) {
  return { x: spring(omega, zeta), y: spring(omega, zeta), z: spring(omega, zeta) };
}

type Pose = { x: number; y: number; z: number };

// ---------------------------------------------------------------------------
// L'animation
// ---------------------------------------------------------------------------

/** Crée l'animation (à affecter à `viewer.animation`). Chaque appel a son propre état. */
export function createBoredAnimation(): FunctionAnimation {
  // Inertie de chaque articulation (raideur, amortissement) : souple et sans rebond partout ;
  // la tête un peu plus vive, le corps et les jambes plus lents, les avant-bras juste après les bras.
  const joints = {
    head: joint(5.5, 0.95),
    body: joint(3, 1),
    leftArm: joint(4.5, 0.9),
    rightArm: joint(4.8, 0.9),
    leftElbow: joint(5, 0.9),
    rightElbow: joint(5.5, 0.9),
    leftLeg: joint(3.5, 1),
    rightLeg: joint(3.5, 1),
  };

  // Regard : un point fixé quelques secondes, puis un coup d'œil vers un autre point.
  let gazeYaw = 0;
  let gazePitch = 0.1;
  let nextGlance = 0.8;
  // Appui : jambe qui porte le poids (−1 ou +1), changé à des moments irréguliers.
  let stance = 1;
  let nextShift = 4 + Math.random() * 4;
  let first = true;

  return new FunctionAnimation((player, t, delta) => {
    const skin = player.skin as unknown as Skin;
    // Pas de temps borné : après une pause (onglet masqué), on ne veut pas de saut violent.
    const dt = Math.min(Math.max(delta, 0), 1 / 30);

    // --- Décisions « humaines » à des moments irréguliers ---
    if (t >= nextGlance) {
      gazeYaw = -0.38 + Math.random() * 0.72;           // de la gauche à la droite
      gazePitch = 0.03 + Math.random() * 0.16;           // plutôt vers le bas (il s'ennuie)
      nextGlance = t + 2 + Math.random() * 3.5;
    }
    if (t >= nextShift) {
      stance = -stance;
      nextShift = t + 5 + Math.random() * 7;
    }

    const { kind, k, local } = gestureAt(t);
    const yawn = kind === 'yawn' ? k : 0;
    const wave = kind === 'wave' ? k : 0;
    const groove = kind === 'groove' ? k : 0;
    const idle = 1 - k;

    // Respiration (~4 s par cycle, jamais tout à fait régulière) et micro-mouvements.
    const breath = Math.sin(t * 1.5 + 0.3 * wobble(t * 0.2, 1));
    const micro = (seed: number) => wobble(t * 0.6, seed);

    // Musique : `nod` vaut 1 sur chaque temps et 0 entre deux temps, en courbe arrondie ;
    // `sway` balance doucement de −1 à +1 sur deux temps.
    let nod = 0;
    let sway = 0;
    if (kind === 'groove') {
      const beats = local / GROOVE_BEAT;
      nod = Math.pow(0.5 + 0.5 * Math.cos(2 * Math.PI * beats), 1.5);
      sway = Math.sin(Math.PI * beats);
    }

    // ===== Pose cible =====
    const head: Pose = {
      x: (gazePitch + 0.012 * breath + 0.02 * micro(3)) * idle
        + YAWN_HEAD_X * yawn
        + 0.06 * groove,
      y: (gazeYaw + 0.03 * micro(5)) * idle - START_ANGLE * wave + 0.18 * groove,
      z: (0.03 * micro(7) + 0.025 * stance) * idle + 0.1 * wave,
    };
    const body: Pose = {
      // Se cambre un peu en bâillant ; se penche du côté opposé au bras qui fait coucou.
      x: -0.04 * yawn + 0.01 * breath,
      y: 0,
      z: -0.018 * stance * idle + 0.035 * wave,
    };
    // Épaules : montent un peu en bâillant (on s'étire), suivent le coup de tête en musique.
    const shoulders = 0.06 * yawn;
    const armSway = 0.025 * breath;
    const leftArm: Pose = { x: 0.03 * micro(11), y: 0, z: ARM_REST_Z + armSway + shoulders + 0.06 * yawn };
    const restRightZ = -ARM_REST_Z - armSway - shoulders;
    const rightArm: Pose = { x: 0.03 * micro(13), y: 0, z: restRightZ };
    const restElbow = -0.12 - 0.04 * breath;
    const leftElbow: Pose = { x: restElbow, y: 0, z: 0 };
    const rightElbow: Pose = { x: restElbow, y: 0, z: 0 };

    if (kind === 'wave') {
      rightArm.x = lerp(rightArm.x, WAVE_ARM_X, wave);
      rightArm.z = lerp(restRightZ, WAVE_ARM_Z, wave);
      rightElbow.x = lerp(restElbow, 0, wave);
      rightElbow.z = lerp(0, WAVE_ELBOW_Z, wave);
    } else if (kind === 'yawn') {
      rightArm.x = lerp(rightArm.x, YAWN_ARM_X, yawn);
      rightArm.z = lerp(restRightZ, YAWN_ARM_Z, yawn);
      rightElbow.x = lerp(restElbow, YAWN_ELBOW_X, yawn);
    }

    // Jambes : la jambe d'appui reste droite, l'autre se détend (genou un peu en avant) ;
    // les hanches se décalent du côté de l'appui. Tapotement du pied droit en musique.
    const relaxed = 0.07;
    const hips = 0.03 * stance * idle;
    const leftLeg: Pose = { x: stance > 0 ? -relaxed * idle : 0, y: 0, z: hips + (stance > 0 ? 0.03 : 0) * idle };
    const rightLeg: Pose = {
      x: (stance < 0 ? -relaxed : 0) * idle,
      y: 0,
      z: hips - (stance < 0 ? 0.03 : 0) * idle,
    };

    // ===== Les articulations suivent la cible avec leur inertie =====
    const apply = (part: Part | undefined, j: ReturnType<typeof joint>, target: Pose) => {
      if (!part) return;
      if (first) {
        // Première image : on part directement de la pose cible (pas de « mise en place » visible).
        j.x.value = target.x; j.y.value = target.y; j.z.value = target.z;
      }
      part.rotation.x = follow(j.x, target.x, dt);
      part.rotation.y = follow(j.y, target.y, dt);
      part.rotation.z = follow(j.z, target.z, dt);
    };
    apply(skin.head, joints.head, head);
    apply(skin.body, joints.body, body);
    apply(skin.leftArm, joints.leftArm, leftArm);
    apply(skin.rightArm, joints.rightArm, rightArm);
    apply(skin.leftArm.userData.elbow, joints.leftElbow, leftElbow);
    apply(skin.rightArm.userData.elbow, joints.rightElbow, rightElbow);
    apply(skin.leftLeg, joints.leftLeg, leftLeg);
    apply(skin.rightLeg, joints.rightLeg, rightLeg);
    first = false;

    // ===== Mouvements rapides et réguliers, ajoutés par-dessus (déjà fluides : ce sont des sinus) =====
    // Musique : hochement de tête, balancement, épaules et pied qui suivent le temps.
    if (groove > 0) {
      skin.head.rotation.x += GROOVE_NOD * nod * groove;
      skin.head.rotation.z += GROOVE_SWAY * sway * groove;
      skin.leftArm.rotation.z += 0.03 * nod * groove;
      skin.rightArm.rotation.z -= 0.03 * nod * groove;
      skin.rightLeg.rotation.x -= 0.08 * nod * groove;
    }
    // Coucou : la main se balance de part et d'autre, l'amplitude suit l'enveloppe du geste.
    const rightElbowPart = skin.rightArm.userData.elbow;
    if (wave > 0 && rightElbowPart) {
      rightElbowPart.rotation.z += WAVE_SWING * Math.sin(local * WAVE_SPEED) * smooth((local - 0.3) / 0.5) * wave;
    }
  });
}
