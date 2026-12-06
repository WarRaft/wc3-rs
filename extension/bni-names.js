/**
 * Which files are BNI by their name, as the server says it
 * (`Language::from_path`, its list `BNI_FILES`, which its test checks
 * against this one): `.bni`, of `.txt` files only the game's BNI ones
 * and a map's `war3map*.txt` (`war3mapSkin.txt` ...), and the patches
 * to those (`TriggerData.patch.txt`). Names in any case: the game's
 * files are written in any (`war3mapskin.txt`), so this is checked here
 * rather than by `package.json`'s names, which match exactly.
 */
const path = require('path')

/** The game's `.txt` files that are BNI, lowercase. */
const BNI_FILES = new Set([
    'aieditordata.txt',
    'campaignabilityfunc.txt',
    'campaignabilitystrings.txt',
    'campaignstrings.txt',
    'campaignstrings_exp.txt',
    'campaignunitfunc.txt',
    'campaignunitstrings.txt',
    'campaignupgradefunc.txt',
    'campaignupgradestrings.txt',
    'commandfunc.txt',
    'commandstrings.txt',
    'commonabilityfunc.txt',
    'commonabilitystrings.txt',
    'humanabilityfunc.txt',
    'humanabilitystrings.txt',
    'humanunitfunc.txt',
    'humanunitstrings.txt',
    'humanupgradefunc.txt',
    'humanupgradestrings.txt',
    'itemabilityfunc.txt',
    'itemabilitystrings.txt',
    'itemfunc.txt',
    'itemstrings.txt',
    'macstrings.txt',
    'macworldeditstrings.txt',
    'miscdata.txt',
    'miscgame.txt',
    'miscui.txt',
    'neutralabilityfunc.txt',
    'neutralabilitystrings.txt',
    'neutralunitfunc.txt',
    'neutralunitstrings.txt',
    'neutralupgradefunc.txt',
    'neutralupgradestrings.txt',
    'nightelfabilityfunc.txt',
    'nightelfabilitystrings.txt',
    'nightelfunitfunc.txt',
    'nightelfunitstrings.txt',
    'nightelfupgradefunc.txt',
    'nightelfupgradestrings.txt',
    'orcabilityfunc.txt',
    'orcabilitystrings.txt',
    'orcunitfunc.txt',
    'orcunitstrings.txt',
    'orcupgradefunc.txt',
    'orcupgradestrings.txt',
    'telemetry.txt',
    'tipstrings.txt',
    'triggerdata.txt',
    'triggerstrings.txt',
    'undeadabilityfunc.txt',
    'undeadabilitystrings.txt',
    'undeadunitfunc.txt',
    'undeadunitstrings.txt',
    'undeadupgradefunc.txt',
    'undeadupgradestrings.txt',
    'uniteditordata.txt',
    'unitglobalstrings.txt',
    'war3skins.txt',
    'worldeditdata.txt',
    'worldeditgamestrings.txt',
    'worldeditlayout.txt',
    'worldeditstrings.txt',
])

/**
 * Is the file at `file` (a path) BNI by its name?
 *
 * @param {string} file
 */
function isBni(file) {
    let name = path.basename(file).toLowerCase()
    if (name.endsWith('.bni')) return true
    // A patch to one: `TriggerData.patch.txt`.
    if (name.endsWith('.patch.txt')) name = name.slice(0, -'.patch.txt'.length) + '.txt'
    return BNI_FILES.has(name) || (name.startsWith('war3map') && name.endsWith('.txt'))
}

module.exports = {BNI_FILES, isBni}
