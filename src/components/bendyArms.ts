// ============================================================================
//  Fichier généré par Claude (Anthropic) via Claude Code le 09/12/2026.
// ============================================================================

// Bras articulés pour le joueur 3D de skin3d : chaque bras (un pavé de 4×12×4 dans Minecraft)
// est remplacé par deux demi-pavés de 6 de haut, le haut du bras et l'avant-bras, reliés par un
// coude. Les animations (boredAnimation.ts) peuvent alors plier le coude : main devant la bouche
// quand il bâille, avant-bras dressé qui s'agite quand il fait coucou.
//
// On ne modifie pas la librairie : on ajoute nos demi-pavés dans le même groupe que le bras d'origine,
// avec les mêmes matériaux (donc la même texture du skin), et on masque les pavés d'origine.
// Chaque demi-pavé reprend la moitié haute ou basse de la texture du bras, en refaisant le calcul
// de coordonnées de texture de skin3d (fonction `setUVs` de model.js) sur une demi-hauteur.
//
// Les définitions de types de three.js ne sont pas installées : on décrit ci-dessous, à la main,
// la petite partie des objets three.js qu'on utilise.

type Vec3 = { x: number; y: number; z: number; set(x: number, y: number, z: number): unknown };
type UvAttribute = { set(values: ArrayLike<number>): void; needsUpdate: boolean };
type Geometry = { attributes: { uv: UvAttribute } };
type Object3D = {
  position: Vec3;
  rotation: Vec3;
  scale: Vec3;
  visible: boolean;
  children: Object3D[];
  userData: Record<string, unknown>;
  add(...objects: Object3D[]): unknown;
};
type MeshLike = Object3D & { geometry: Geometry; material: unknown };

/** Un bras de skin3d : groupe de l'épaule → groupe « pivot » → pavés intérieur et extérieur. */
type Arm = Object3D;
/** Le modèle de skin de skin3d (seules les propriétés utilisées ici). */
export type SkinModel = { rightArm: Arm; leftArm: Arm; modelType: string };

/** Les pièces qu'on ajoute à un bras. `elbow` est le coude, que les animations font pivoter. */
type ArmSegments = {
  elbow: Object3D;
  upperInner: MeshLike;
  upperOuter: MeshLike;
  foreInner: MeshLike;
  foreOuter: MeshLike;
};

/** Taille de la texture d'un skin (skin3d convertit les anciens skins 64×32 en 64×64). */
const TEX = 64;
/** Hauteur d'un demi-bras, en pixels de skin (le bras entier en fait 12). */
const HALF = 6;
/** Les couches extérieures (manches) sont un peu plus grandes que le bras : +0,5 en largeur et profondeur. */
const OUTER_GROW = 0.5;

/** Emplacement des bras dans la texture d'un skin : couche intérieure et couche extérieure. */
const UV = {
  rightArm: { inner: [40, 16], outer: [40, 32] },
  leftArm: { inner: [32, 48], outer: [48, 48] },
} as const;

/**
 * Coordonnées de texture d'un pavé, comme `setUVs` de skin3d, mais pour une tranche du bras :
 * les faces latérales ne prennent que les lignes `row0` à `row1` (sur 12) de la texture.
 * L'ordre des faces et des sommets est celui d'une BoxGeometry de three.js :
 * droite, gauche, dessus, dessous, avant, arrière.
 */
function setSliceUVs(geometry: Geometry, u: number, v: number, w: number, d: number, row0: number, row1: number) {
  // Une face = 4 sommets [x, y] dans l'ordre de skin3d (bas-gauche, bas-droite, haut-droite, haut-gauche).
  const face = (x1: number, y1: number, x2: number, y2: number): number[][] => [
    [x1 / TEX, 1 - y2 / TEX],
    [x2 / TEX, 1 - y2 / TEX],
    [x2 / TEX, 1 - y1 / TEX],
    [x1 / TEX, 1 - y1 / TEX],
  ];
  const top = face(u + d, v, u + w + d, v + d);
  const bottom = face(u + w + d, v, u + w * 2 + d, v + d);
  const left = face(u, v + d + row0, u + d, v + d + row1);
  const front = face(u + d, v + d + row0, u + w + d, v + d + row1);
  const right = face(u + w + d, v + d + row0, u + w + d * 2, v + d + row1);
  const back = face(u + w + d * 2, v + d + row0, u + w * 2 + d * 2, v + d + row1);
  // Même permutation des sommets que skin3d pour chaque face.
  const faces = [
    [right[3], right[2], right[0], right[1]],
    [left[3], left[2], left[0], left[1]],
    [top[3], top[2], top[0], top[1]],
    [bottom[0], bottom[1], bottom[3], bottom[2]],
    [front[3], front[2], front[0], front[1]],
    [back[3], back[2], back[0], back[1]],
  ];
  geometry.attributes.uv.set(faces.flat(2));
  geometry.attributes.uv.needsUpdate = true;
}

/** Crée un pavé du même type que `model` (BoxGeometry de taille 1, mis à l'échelle ensuite). */
function newMesh(model: MeshLike): MeshLike {
  const GeometryClass = (model.geometry as unknown as { constructor: new () => Geometry }).constructor;
  const MeshClass = (model as unknown as { constructor: new (g: Geometry, m: unknown) => MeshLike }).constructor;
  return new MeshClass(new GeometryClass(), model.material);
}

/** Découpe un bras (ou met à jour un bras déjà découpé, si le skin passe de « slim » à normal). */
function splitArm(arm: Arm, uv: (typeof UV)[keyof typeof UV], slim: boolean) {
  const pivot = arm.children[0];
  if (!pivot) return;
  let segments = arm.userData.segments as ArmSegments | undefined;

  if (!segments) {
    // Les deux pavés d'origine : intérieur (bras) et extérieur (manche).
    const [inner, outer] = pivot.children as MeshLike[];
    if (!inner || !outer) return;
    const GroupClass = (pivot as unknown as { constructor: new () => Object3D }).constructor;
    const elbow = new GroupClass();
    segments = {
      elbow,
      upperInner: newMesh(inner),
      upperOuter: newMesh(outer),
      foreInner: newMesh(inner),
      foreOuter: newMesh(outer),
    };
    // Le pivot est au milieu du bras : c'est là qu'on place le coude.
    pivot.add(segments.upperInner, segments.upperOuter, elbow);
    elbow.add(segments.foreInner, segments.foreOuter);
    inner.visible = false;
    outer.visible = false;
    arm.userData.segments = segments;
    arm.userData.elbow = elbow;
  }

  const w = slim ? 3 : 4;
  const { upperInner, upperOuter, foreInner, foreOuter } = segments;
  // Haut du bras : de 0 à +6 au-dessus du coude ; avant-bras : de 0 à −6 en dessous.
  upperInner.scale.set(w, HALF, 4);
  upperInner.position.set(0, HALF / 2, 0);
  foreInner.scale.set(w, HALF, 4);
  foreInner.position.set(0, -HALF / 2, 0);
  upperOuter.scale.set(w + OUTER_GROW, HALF + OUTER_GROW / 2, 4 + OUTER_GROW);
  upperOuter.position.set(0, (HALF + OUTER_GROW / 2) / 2, 0);
  foreOuter.scale.set(w + OUTER_GROW, HALF + OUTER_GROW / 2, 4 + OUTER_GROW);
  foreOuter.position.set(0, -(HALF + OUTER_GROW / 2) / 2, 0);
  // Texture : lignes 0 à 6 du bras pour le haut, 6 à 12 pour l'avant-bras.
  setSliceUVs(upperInner.geometry, uv.inner[0], uv.inner[1], w, 4, 0, HALF);
  setSliceUVs(foreInner.geometry, uv.inner[0], uv.inner[1], w, 4, HALF, HALF * 2);
  setSliceUVs(upperOuter.geometry, uv.outer[0], uv.outer[1], w, 4, 0, HALF);
  setSliceUVs(foreOuter.geometry, uv.outer[0], uv.outer[1], w, 4, HALF, HALF * 2);
}

/**
 * Coupe les deux bras du joueur en deux. À appeler après chaque `loadSkin` : un nouveau skin peut
 * changer de modèle (bras fins « slim » ou normaux), ce qui change la largeur des bras.
 */
export function splitArms(skin: SkinModel) {
  const slim = skin.modelType === 'slim';
  splitArm(skin.rightArm, UV.rightArm, slim);
  splitArm(skin.leftArm, UV.leftArm, slim);
}
