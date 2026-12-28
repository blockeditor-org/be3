// The game's scripts by layer, for whatever runs them without a page.
// In the order index.html loads them.
export const LAYERS = {
    city: ["city/letters", "city/build", "city/windows", "city/finish", "city/space", "city/rooms", "city/fit", "city/dwell", "city/alcoves", "city/parlour", "city/work", "city/layout", "city/crag", "city/giant", "city/upper", "city/skyway", "tables/flow", "city/uses", "city/ways", "city/signnet", "city/fingerposts", "city/rise", "city/houses", "city/cottage", "city/homes", "city/city", "city/plans", "city/public", "city/pieces", "city/gear", "city/hung", "city/halls", "city/trades", "city/place", "city/water", "city/sites", "city/market", "city/heat", "city/bath", "city/vaults", "city/undercroft", "city/wicker", "city/backs", "city/library", "city/square", "city/slip", "city/greenhouse", "city/dock", "city/rigging", "city/rigging-build", "city/weirs", "city/weirs-build", "city/cages", "city/belts", "city/under", "city/under-build", "city/faults", "city/raise"],
    days: ["days/people", "days/rails", "days/ties", "days/pastimes", "days/under-days", "tables/busy", "days/lifts", "days/economy", "days/home", "days/power", "days/materials", "days/mills", "days/water", "days/weather", "days/visits", "days/works", "days/mends", "days/stores"],
    life: ["life/looks", "life/gestures", "life/keepsakes", "life/belongings", "life/walk", "life/together", "life/things", "life/hands", "life/chores", "life/machines", "life/stores", "life/works", "life/water", "life/dock", "life/mends", "life/vine", "life/heat", "life/access", "life/traces", "life/outside", "life/rainwear", "life/animals", "life/shelter", "life/beasts", "life/roam"],
    player: ["player/player", "player/bodies", "player/live", "player/shut", "player/cars", "player/route", "player/spacewalk", "player/carry", "player/fixtures", "player/opened"],
};
// What the page has and the other layers call.
export const STUBS = `
const nothing = () => {}, bench = null, say = nothing, news = nothing, sound = new Proxy({}, { get: () => nothing });
class Display { draw() {} mesh() { return new THREE.Object3D(); } }
const disp = {}, $ = () => ({ style: {} });
`;
