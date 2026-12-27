// The game's scripts by layer, for whatever runs them without a page.
// In the order index.html loads them.
export const LAYERS = {
    city: ["city/letters", "city/build", "city/windows", "city/space", "city/rooms", "city/fit", "city/dwell", "city/work", "city/layout", "city/crag", "city/giant", "city/upper", "city/skyway", "tables/flow", "city/uses", "city/ways", "city/signnet", "city/fingerposts", "city/rise", "city/houses", "city/homes", "city/city", "city/plans", "city/public", "city/place", "city/sites", "city/market", "city/bath", "city/vaults", "city/undercroft", "city/wicker", "city/backs", "city/library", "city/square", "city/slip", "city/cages", "city/belts", "city/under", "city/under-build", "city/raise"],
    days: ["days/people", "days/rails", "days/ties", "days/under-days", "tables/busy", "days/lifts", "days/economy", "days/home", "days/power", "days/materials", "days/mills", "days/weather", "days/visits", "days/works", "days/stores"],
    life: ["life/looks", "life/gestures", "life/belongings", "life/walk", "life/together", "life/things", "life/hands", "life/chores", "life/machines", "life/stores", "life/works", "life/access", "life/traces", "life/outside", "life/rainwear", "life/animals", "life/shelter", "life/beasts", "life/roam"],
    player: ["player/player", "player/bodies", "player/live", "player/shut", "player/cars", "player/route", "player/spacewalk", "player/carry", "player/fixtures"],
};
// What the page has and the other layers call.
export const STUBS = `
const nothing = () => {}, bench = null, say = nothing, news = nothing, sound = new Proxy({}, { get: () => nothing });
class Display { draw() {} mesh() { return new THREE.Object3D(); } }
const disp = {}, $ = () => ({ style: {} });
`;
