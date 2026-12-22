# Rendu 2D et intégration future de Direct3D 11

> Auteur : codex · 2026-12-22

## Chemin livré

Le jeu utilise le même Painter pour la skin et les objets de jeu. Le pont accumule les triangles dans un Frame puis soumet ce flux à chaque changement de découpe ou passage à une primitive egui. Une image peut donc contenir plusieurs Frame. Le backend actif par défaut est WgpuLayer. Il enregistre un callback dans la couche courante, au même emplacement que la géométrie dans l’ordre de dessin.

Le backend wgpu prépare un emplacement de buffers par callback. Le compteur de frame de l’hôte permet de les réutiliser seulement après la préparation de tous les callbacks de la frame précédente. La passe partage la cible, la découpe et les textures avec egui. Le pipeline du jeu est défini dans crates/framework/src/render/wgpu.rs et mesh.wgsl. Le profileur comptabilise chaque draw réellement émis.

## Contrat commun

| Donnée | Interprétation |
|---|---|
| Vertex.pos | Pixels logiques, origine en haut à gauche, Y vers le bas |
| Vertex.uv | Coordonnées de texture normalisées |
| Vertex.color | Quatre octets RGBA prémultipliés en espace gamma |
| Frame.indices | Indices u32 absolus dans le tableau de sommets de cette soumission |
| Batch.indices | Plage d’indices à fin exclusive, multiples de trois |
| Frame.clip | Limites gauche, haut, droite, bas en pixels logiques |
| TextureId::White | Source blanche pour géométrie sans image |
| TextureId::Managed et User | Identifiants opaques à résoudre dans le registre de l’hôte |

Les lots contigus de même texture fusionnent. Le tri global par texture est exclu pour conserver les transparences. Un Renderer reçoit la propriété du flux et peut le conserver jusqu’au passage GPU. Le test same_draws_can_target_a_non_wgpu_host injecte un enregistreur via set_renderer, sans périphérique GPU.

## Portage Direct3D 11 restant

1. Créer un hôte Windows sélectionné au démarrage avant la création de surface. Il sera propriétaire du périphérique D3D11, du contexte immédiat, de la swapchain DXGI et du redimensionnement. Une seule API doit présenter la fenêtre.
2. Détacher la gestion des textures du backend egui-wgpu. Alimenter un registre D3D11 avec les créations, mises à jour partielles et libérations, y compris les atlas de texte. Une libération doit attendre la dernière commande qui référence la texture.
3. Implémenter Renderer avec une file ordonnée. Convertir la découpe en pixels physiques en tenant compte du DPI et la borner à la surface. Ajouter le shader HLSL, le mélange prémultiplié, les buffers d’indices et de sommets dynamiques et les vues de textures.
4. Composer les éléments egui restants dans le même ordre, soit en adaptant leurs maillages au flux commun, soit après migration de ces éléments. Enregistrer seulement les lots Ritsu et continuer à présenter egui via wgpu ne suffit pas pour obtenir un hôte D3D11.
5. Intégrer les compteurs de dessins et de triangles, puis les requêtes temporelles D3D11 avec détection des intervalles invalides. Garder les mesures absentes si indisponibles.
6. Valider le même replay en modes fenêtré et plein écran avec plusieurs DPI, une skin HD, une transparence, un changement de taille et une perte de focus. Comparer les images, les scores et les percentiles à cadence égale avant de rendre le choix disponible.

DirectX 12 reste une préférence à l’intérieur de wgpu. L’ajout de Direct3D 11 demandera un choix d’hôte distinct.
