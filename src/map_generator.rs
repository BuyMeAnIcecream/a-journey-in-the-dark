use rand::seq::SliceRandom;
use rand::Rng;

use crate::dungeon::{Dungeon, Room};
use crate::tile_registry::TileRegistry;
use crate::game_object::{GameObject, GameObjectRegistry};
use crate::entity::{Entity, EntityController};
use crate::consumable::Consumable;
use crate::chest::Chest;
use crate::config::LevelConfig;

/// The entity ID the boss of a level always has.
pub const BOSS_ID: &str = "boss";

/// A freshly generated depth: the map and everything on it except the players.
pub struct GeneratedMap {
    pub dungeon: Dungeon,
    pub monsters: Vec<Entity>,
    pub consumables: Vec<Consumable>,
    pub chests: Vec<Chest>,
    /// None on a depth whose boss stands where the stairs would be
    pub stairs: Option<(usize, usize)>,
}

pub struct MapGenerator;

impl MapGenerator {
    /// A new map with its monsters, chests and stairs (or boss) placed. Closed chests are in
    /// `dungeon.blocked`, so monsters walk around them.
    pub fn generate_map(
        tile_registry: &TileRegistry,
        object_registry: &GameObjectRegistry,
        level_config: Option<&LevelConfig>,
    ) -> GeneratedMap {
        let (min_rooms, max_rooms) = level_config.map_or((8, 12), |l| (l.min_rooms, l.max_rooms));
        let mut dungeon = Dungeon::new_with_room_count(80, 50, tile_registry, min_rooms, max_rooms);
        let start = dungeon.start();
        let mut rng = rand::thread_rng();

        // Monsters: only those the level allows (all of them with no level config)
        let monster_templates: Vec<&GameObject> = match level_config {
            Some(level) => object_registry.get_monster_characters()
                .into_iter()
                .filter(|obj| level.allowed_monsters.contains(&obj.id))
                .collect(),
            None => object_registry.get_monster_characters(),
        };
        let (min_monsters, max_monsters) = level_config
            .map_or((1, 1), |l| (l.min_monsters_per_room, l.max_monsters_per_room));

        let mut monsters: Vec<Entity> = Vec::new();
        if !monster_templates.is_empty() {
            for room in &dungeon.rooms {
                let mut spots: Vec<(usize, usize)> = room_floor(&dungeon, room)
                    .filter(|&p| p != start && !monsters.iter().any(|m| (m.x, m.y) == p))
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
        // waits there instead: beating it is the way out.
        let mut stairs = Self::place_stairs(&dungeon, start, object_registry);
        let boss = level_config
            .and_then(|level| level.boss.as_deref())
            .and_then(|id| object_registry.get_object(id));
        if let (Some(boss), Some((x, y))) = (boss, stairs) {
            monsters.retain(|e| (e.x, e.y) != (x, y));
            monsters.push(Entity::from_object(boss, BOSS_ID.to_string(), x, y, EntityController::AI));
            stairs = None;
        }

        // Consumables only drop from monsters, chests and shops, so a new map has none
        let consumables = Vec::new();

        // Chests: at most one per room, in as many rooms as the level asks for
        let mut chests = Vec::new();
        let chest_templates: Vec<&GameObject> = object_registry.get_all_objects()
            .into_iter()
            .filter(|obj| obj.object_type == "chest")
            .collect();
        if !chest_templates.is_empty() {
            let target = level_config.map_or(dungeon.rooms.len() / 2, |l| l.chest_count as usize);
            let mut rooms: Vec<&Room> = dungeon.rooms.iter().collect();
            rooms.shuffle(&mut rng);
            for room in rooms {
                if chests.len() >= target {
                    break;
                }
                // Only with floor all around: a closed chest is solid to monsters, and on a
                // room's edge or a corridor it could cut off their only way through
                let spots: Vec<(usize, usize)> = room_floor(&dungeon, room)
                    .filter(|&p| p != start && stairs != Some(p) && !monsters.iter().any(|m| (m.x, m.y) == p))
                    .filter(|&(x, y)| x >= 1 && y >= 1
                        && (y - 1..=y + 1).all(|ny| (x - 1..=x + 1).all(|nx| dungeon.is_walkable(nx, ny))))
                    .collect();
                if let Some(&(x, y)) = spots.choose(&mut rng) {
                    let template = chest_templates.choose(&mut rng).unwrap();
                    chests.push(Chest {
                        id: format!("chest_{}", chests.len()),
                        x,
                        y,
                        object_id: template.id.clone(),
                        is_open: false,
                    });
                }
            }
        }
        dungeon.blocked.extend(chests.iter().map(|c| (c.x, c.y)));

        GeneratedMap { dungeon, monsters, consumables, chests, stairs }
    }

    /// Where the stairs go: near the middle of the room farthest from `start`. None if the
    /// config has no "stairs" object.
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
        for r in 0..=5usize {
            for y in cy.saturating_sub(r)..=cy + r {
                for x in cx.saturating_sub(r)..=cx + r {
                    if dungeon.is_walkable(x, y) {
                        return Some((x, y));
                    }
                }
            }
        }
        None
    }
}

/// Every floor square inside `room`.
fn room_floor<'a>(dungeon: &'a Dungeon, room: &Room) -> impl Iterator<Item = (usize, usize)> + 'a {
    let (x0, y0, w, h) = (room.x, room.y, room.width, room.height);
    (y0..y0 + h)
        .flat_map(move |y| (x0..x0 + w).map(move |x| (x, y)))
        .filter(|&(x, y)| dungeon.is_walkable(x, y))
}
