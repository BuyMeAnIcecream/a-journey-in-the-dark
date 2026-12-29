use rand::seq::SliceRandom;
use rand::Rng;

use crate::dungeon::{Corridors, Dungeon, Planting, Room};
use crate::tile::Tile;
use crate::tile_registry::TileRegistry;
use crate::game_object::{GameObject, GameObjectRegistry};
use crate::entity::{Entity, EntityController};
use crate::consumable::Consumable;
use crate::chest::Chest;
use crate::config::{LevelConfig, Location};
use crate::ai::AGGRO_RANGE;

/// What a dwarf finds behind a cracked wall (see `MapGenerator::fill_alcove`)
pub enum AlcoveFind {
    Monster(Box<Entity>),
    Chest(Chest),
    Loot(Consumable),
    Nothing,
}

/// The entity ID the boss of a level always has.
pub const BOSS_ID: &str = "boss";

/// A freshly generated depth: the map and everything on it except the players.
pub struct GeneratedMap {
    pub dungeon: Dungeon,
    pub monsters: Vec<Entity>,
    pub chests: Vec<Chest>,
    /// None on a depth with a boss: its stairs open where he falls
    pub stairs: Option<(usize, usize)>,
}

pub struct MapGenerator;

impl MapGenerator {
    /// A new map with its monsters, chests and stairs (or boss) placed, cut from `location`'s
    /// rock with its floor, and grown with its plants. Closed chests are in `dungeon.blocked`,
    /// so monsters walk around them.
    pub fn generate_map(
        tile_registry: &TileRegistry,
        object_registry: &GameObjectRegistry,
        level_config: Option<&LevelConfig>,
        location: &Location,
    ) -> GeneratedMap {
        let (min_rooms, max_rooms) = level_config.map_or((8, 12), |l| (l.min_rooms, l.max_rooms));
        let corridors = level_config.map_or_else(Corridors::default, LevelConfig::corridors);
        let mut dungeon = Dungeon::new_with_room_count(80, 50, tile_registry.location_tiles(location), min_rooms, max_rooms, corridors);
        if let Some(depth) = level_config {
            Self::plant(&mut dungeon, object_registry, depth, location);
        }
        let start = dungeon.start();
        // Nobody arrives in the middle of a fight: no monster is close enough to notice whoever
        // lands on the start, or a friend on the square beside it
        let noticed = |(x, y): (usize, usize)| start.0.abs_diff(x).max(start.1.abs_diff(y)) <= AGGRO_RANGE + 1;
        let mut rng = rand::thread_rng();

        let monster_templates = Self::monster_templates(object_registry, level_config);
        let (min_monsters, max_monsters) = level_config
            .map_or((1, 1), |l| (l.min_monsters_per_room, l.max_monsters_per_room));

        let mut monsters: Vec<Entity> = Vec::new();
        if !monster_templates.is_empty() {
            for room in &dungeon.rooms {
                let mut spots: Vec<(usize, usize)> = room_floor(&dungeon, room)
                    .filter(|&p| !noticed(p) && !monsters.iter().any(|m| (m.x, m.y) == p))
                    .collect();
                if spots.is_empty() {
                    continue;
                }
                spots.shuffle(&mut rng);
                let count = (rng.gen_range(min_monsters..=max_monsters) as usize).min(spots.len());
                for &(x, y) in &spots[..count] {
                    let template = monster_templates.choose(&mut rng).unwrap();
                    let id = format!("monster_{}", monsters.len());
                    monsters.push(Entity::from_object(template, id, x, y, EntityController::AI));
                }
            }
        }

        // Stairs in the room farthest from the start. On a level with a boss, the boss
        // waits there instead: beating it is the way out, by the stairs that open where it falls.
        let mut stairs = Self::place_stairs(&dungeon, start, object_registry);
        let boss = level_config
            .and_then(|level| level.boss.as_deref())
            .and_then(|id| object_registry.get_object(id));
        if let (Some(boss), Some((x, y))) = (boss, stairs) {
            monsters.retain(|e| (e.x, e.y) != (x, y));
            monsters.push(Entity::from_object(boss, BOSS_ID.to_string(), x, y, EntityController::AI));
            stairs = None;
        }

        if let Some(depth) = level_config {
            dungeon.seal_alcoves(depth.alcoves as usize);
            for room in &mut dungeon.secrets {
                room.contents = depth.alcove_contents.choose(&mut rng).cloned();
            }
        }

        // Chests: at most one per room, in as many rooms as the level asks for
        let target = level_config.map_or(dungeon.rooms.len() / 2, |l| l.chest_count as usize);
        let taken: Vec<(usize, usize)> = monsters.iter().map(|m| (m.x, m.y)).chain([start]).chain(stairs).collect();
        let chests = Self::place_chests(&mut dungeon, object_registry, target, &taken, &[], "chest_");

        GeneratedMap { dungeon, monsters, chests, stairs }
    }

    /// Everything that stands, lies and grows on `depth`. A formal place (`planting` on the
    /// location) is laid out room by room; anywhere else grows wild: monuments first, then the
    /// trees, giants first while there is room, which keep clear of the monuments, and the
    /// fungus and bushes round them.
    fn plant(dungeon: &mut Dungeon, registry: &GameObjectRegistry, depth: &LevelConfig, location: &Location) {
        let bare = |t: &Tile| location.floors.contains(&t.tile_id);
        let landmark = depth.landmark.as_deref().and_then(|id| registry.get_object(id));
        if location.planting == "formal" {
            Self::grow_fungus(dungeon, registry, depth, location);
            dungeon.plant_formally(&Planting {
                landmark,
                stones: objects(registry, &location.pillars),
                giants: objects(registry, &location.giants),
                trees: objects(registry, &location.trees),
                patterns: objects(registry, &location.patterns),
                plants: objects(registry, &location.bushes),
                stone_rooms: depth.pillar_percent,
                giant_rooms: depth.giant_percent,
                avenue_rooms: depth.tree_percent,
                pattern_rooms: depth.pattern_percent,
                bed_rooms: depth.bush_percent,
            }, bare);
            return;
        }
        dungeon.raise_monuments(landmark, &objects(registry, &location.pillars), depth.pillar_percent);
        dungeon.plant_giants(&objects(registry, &location.giants), depth.giant_percent);
        dungeon.plant_trees(&objects(registry, &location.trees), depth.tree_percent);
        dungeon.lay_patterns(&objects(registry, &location.patterns), depth.pattern_percent, bare);
        Self::grow_fungus(dungeon, registry, depth, location);
        dungeon.grow_bushes(&objects(registry, &location.bushes), depth.bush_percent, bare);
    }

    /// The location's fungus along the room walls, and its sprigs round that
    fn grow_fungus(dungeon: &mut Dungeon, registry: &GameObjectRegistry, depth: &LevelConfig, location: &Location) {
        if let Some(fungus) = registry.get_object(&location.fungus) {
            dungeon.grow_along_walls(fungus, depth.fungus_percent);
            if let Some(sprig) = registry.get_object(&location.fungus_sprig) {
                dungeon.scatter_around(&location.fungus, sprig, sprig.scatter_percent.unwrap_or(0));
            }
        }
    }

    /// Up to `count` closed chests, one a room, rooms without a chest first (`existing` are
    /// the chests already there). Never on `taken`, and only with floor all around: a closed
    /// chest is solid to monsters, and on a room's edge or in a corridor it could cut off their
    /// only way through. Each goes into `dungeon.blocked`.
    pub fn place_chests(
        dungeon: &mut Dungeon,
        registry: &GameObjectRegistry,
        count: usize,
        taken: &[(usize, usize)],
        existing: &[Chest],
        id_prefix: &str,
    ) -> Vec<Chest> {
        let templates: Vec<&GameObject> = registry.get_all_objects()
            .into_iter()
            .filter(|obj| obj.object_type == "chest")
            .collect();
        if templates.is_empty() {
            return Vec::new();
        }
        let mut rng = rand::thread_rng();
        let mut rooms: Vec<Room> = dungeon.rooms.clone();
        rooms.shuffle(&mut rng);
        let has_chest = |room: &Room| existing.iter().any(|c| room.contains(c.x, c.y));
        rooms.sort_by_key(has_chest);

        let mut chests = Vec::new();
        for room in rooms {
            if chests.len() >= count {
                break;
            }
            let spots: Vec<(usize, usize)> = room_floor(dungeon, &room)
                .filter(|p| !taken.contains(p))
                .filter(|&(x, y)| x >= 1 && y >= 1
                    && (y - 1..=y + 1).all(|ny| (x - 1..=x + 1).all(|nx| dungeon.is_walkable(nx, ny))))
                .collect();
            if let Some(&(x, y)) = spots.choose(&mut rng) {
                let template = templates.choose(&mut rng).unwrap();
                chests.push(Chest {
                    id: format!("{id_prefix}{}", chests.len()),
                    x,
                    y,
                    object_id: template.id.clone(),
                    is_open: false,
                    mimic: false,
                });
                dungeon.blocked.insert((x, y));
            }
        }
        chests
    }

    /// What waits in an alcove that was just broken open, at its `middle`: a monster (object
    /// type "character") lies there asleep, a chest stands there closed, gold is a pile, and
    /// anything else lies there to be picked up. `id` names whatever it makes; an object id the
    /// registry doesn't know leaves it empty. `gold_percent` is the depth's (see `drop_gold`).
    pub fn fill_alcove(registry: &GameObjectRegistry, contents: &str, (x, y): (usize, usize), id: &str, gold_percent: u32) -> AlcoveFind {
        let Some(object) = registry.get_object(contents) else { return AlcoveFind::Nothing };
        match object.object_type.as_str() {
            "character" => {
                let mut sleeper = Entity::from_object(object, id.to_string(), x, y, EntityController::AI);
                sleeper.asleep = true;
                AlcoveFind::Monster(Box::new(sleeper))
            }
            "chest" => AlcoveFind::Chest(Chest {
                id: id.to_string(),
                x,
                y,
                object_id: object.id.clone(),
                is_open: false,
                mimic: false,
            }),
            "gold" => crate::combat::drop_gold(registry, &object.id, x, y, gold_percent).map_or(AlcoveFind::Nothing, AlcoveFind::Loot),
            _ => AlcoveFind::Loot(Consumable::new(x, y, object.id.clone())),
        }
    }

    /// The monsters a level allows (all of them with no level config)
    fn monster_templates<'a>(registry: &'a GameObjectRegistry, level_config: Option<&LevelConfig>) -> Vec<&'a GameObject> {
        registry.get_monster_characters()
            .into_iter()
            .filter(|obj| level_config.is_none_or(|level| level.allowed_monsters.contains(&obj.id)))
            .collect()
    }

    /// Up to `count` more monsters the level allows, for a bigger party: each on free room floor
    /// (not in `taken`), more than a chase's distance from everyone in `dwarves` so nobody is
    /// dropped into a fight. Fewer if the map has no such room left.
    pub fn extra_monsters(
        dungeon: &Dungeon,
        registry: &GameObjectRegistry,
        level_config: Option<&LevelConfig>,
        count: usize,
        taken: &[(usize, usize)],
        dwarves: &[(usize, usize)],
        id_prefix: &str,
    ) -> Vec<Entity> {
        let far = |&(x, y): &(usize, usize)| dwarves.iter().all(|&(dx, dy)| x.abs_diff(dx).max(y.abs_diff(dy)) > AGGRO_RANGE);
        let mut spots: Vec<(usize, usize)> = dungeon.rooms.iter()
            .flat_map(|room| room_floor(dungeon, room).collect::<Vec<_>>())
            .filter(|p| !taken.contains(p) && far(p))
            .collect();
        spots.shuffle(&mut rand::thread_rng());
        spots.truncate(count);
        Self::monsters_at(registry, level_config, &spots, id_prefix)
    }

    /// A random monster the level allows on each of `spots`. None if it allows no monsters.
    pub fn monsters_at(registry: &GameObjectRegistry, level_config: Option<&LevelConfig>, spots: &[(usize, usize)], id_prefix: &str) -> Vec<Entity> {
        let templates = Self::monster_templates(registry, level_config);
        let mut rng = rand::thread_rng();
        spots.iter().enumerate().filter_map(|(i, &(x, y))| {
            let template = templates.choose(&mut rng)?;
            Some(Entity::from_object(template, format!("{id_prefix}{i}"), x, y, EntityController::AI))
        }).collect()
    }

    /// Where the stairs go: near the middle of the room farthest from `start`, in plain sight if
    /// the room has such a square: no tree or monument rises in front, nothing grows over them.
    /// Never out in a corridor, which is always bare: a boss stands here too. None if the config
    /// has no "stairs" object.
    pub fn place_stairs(
        dungeon: &Dungeon,
        start: (usize, usize),
        object_registry: &GameObjectRegistry,
    ) -> Option<(usize, usize)> {
        object_registry.get_object("stairs")?;
        let center = |room: &Room| (room.x + room.width / 2, room.y + room.height / 2);
        let room = dungeon.rooms.iter()
            .max_by_key(|room| {
                let (cx, cy) = center(room);
                cx.abs_diff(start.0) + cy.abs_diff(start.1)
            })?;
        let (cx, cy) = center(room);
        // The middle if it's floor, else the nearest floor square around it
        let nearest: Vec<(usize, usize)> = (0..=5usize)
            .flat_map(|r| (cy.saturating_sub(r)..=cy + r).flat_map(move |y| (cx.saturating_sub(r)..=cx + r).map(move |x| (x, y))))
            .filter(|&(x, y)| room.contains(x, y) && dungeon.is_walkable(x, y))
            .collect();
        nearest.iter().find(|&&(x, y)| Self::in_plain_sight(dungeon, x, y, object_registry)).or(nearest.first()).copied()
    }

    /// Whether no decor touches (x, y) and none further down the map rises in front of it
    fn in_plain_sight(dungeon: &Dungeon, x: usize, y: usize, object_registry: &GameObjectRegistry) -> bool {
        const TALLEST: usize = 6;  // no picture is as tall as this, or wider than it to one side
        (y.saturating_sub(1)..y + TALLEST).all(|ny| (x.saturating_sub(TALLEST)..x + TALLEST).all(|nx| {
            let tile = dungeon.tiles.get(ny).and_then(|row| row.get(nx));
            let Some(decor) = tile.and_then(|t| object_registry.get_object(&t.tile_id)).filter(|o| o.object_type == "decor") else {
                return true;
            };
            let (across, down) = (nx.abs_diff(x), ny.abs_diff(y));
            let [width, wide, tall] = [decor.width, decor.picture_width, decor.height].map(|n| n.unwrap_or(1) as usize);
            // The stairs are drawn a little wider than their square, so one square more each way
            let beside = across <= 1 && down <= 1;
            let in_front = !decor.walkable && ny > y && down <= tall && across <= width.max(wide) / 2 + 1;
            !beside && !in_front
        }))
    }
}

/// The objects with these ids that the config has
fn objects<'a>(registry: &'a GameObjectRegistry, ids: &[String]) -> Vec<&'a GameObject> {
    ids.iter().filter_map(|id| registry.get_object(id)).collect()
}

/// Every floor square inside `room`.
fn room_floor<'a>(dungeon: &'a Dungeon, room: &Room) -> impl Iterator<Item = (usize, usize)> + 'a {
    let (x0, y0, w, h) = (room.x, room.y, room.width, room.height);
    (y0..y0 + h)
        .flat_map(move |y| (x0..x0 + w).map(move |x| (x, y)))
        .filter(|&(x, y)| dungeon.is_walkable(x, y))
}

