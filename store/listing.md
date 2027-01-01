# Play Store listing content

Everything to paste into Play Console. The images are in this folder: `play_icon_512.png` (App icon),
`feature_graphic.png` (Feature graphic) and `screenshot_*.png` (Phone screenshots, in order).

## App name (30 chars max)

    Death Dice

## Short description (80 chars max)

    A pixel-art dice game for friends. Roll high, and beware of Mr Eleven.

## Full description (4000 chars max)

Everyone rolls two dice. Highest score wins. Then it gets complicated.

Death Dice is a multiplayer party game for adults. One person hosts, everyone else joins with a four-letter code, and you all throw your dice on the same table.

THE RULES
• Roll doubles and you roll again. Keep matching and you keep going, and strange things happen.
• Finish on 11 and you are Mr Eleven, until someone else takes the title.
• Win three in a row and you earn the death dice. Keep winning to upgrade it, or lose and give it up.

THE TABLE
• Real 3D dice physics: hold to throw harder, or shake your phone to roll
• Everyone sees the same throw, bounce for bounce
• Friends without the app can join from a web browser
• Put the table on a TV or laptop with Big screen

YOUR DICE
• Earn achievements to unlock dice and mats
• See your lifetime stats

No ads and nothing to buy.

For adults only. Death Dice is played as a drinking game, and works just as well with water. Please drink responsibly.

## Store settings

- App or game: Game
- Category: Board
- Email: nick.dave.sullivan@gmail.com
- Website: https://100percentofthetimehotspaghetti.com/deathdice/

## App content answers

- **Privacy policy:** https://github.com/Nick-Sullivan/death-dice/blob/main/docs/privacy-policy.md
- **Ads:** no
- **App access:** all of it needs a login. Make a test account in the production app and type its email and password
  into the Console (never in this repo). Instructions to paste:

      Log in with this account, enter any name, and tap "Host a game". Tap "Next round", then hold and release
      "Roll". One player is enough to try it. To add a second, open the website in a browser and enter the code
      shown at the top left.

- **Target audience:** 18 and over only. Not designed to appeal to children. If the Console offers to restrict
  minors from the app, turn it on.
- **Advertising ID:** not used
- **News, government, financial features, health:** none

### Content rating

Category: Game. Answer yes to these, and no to the rest:

- References to alcohol: yes. The results tell players to drink.
- Crude or sexual humour: yes, mild. One result is called "Cockring hands".
- Players can interact: yes, online. They see each other's nicknames. There's no chat.

No to gambling: it's dice, but there are no stakes, prizes or payments.

### Data safety

- Collects or shares user data: yes
- Encrypted in transit: yes
- Account creation: username (an email address) and password
- Delete account URL: https://github.com/Nick-Sullivan/death-dice/blob/main/docs/delete-account.md
- Delete some data without deleting the account: no

Everything below is collected, not shared (AWS is a service provider) and not ephemeral.

| Data type | Where it is | Required? | Why |
|---|---|---|---|
| Name | Personal info | Required | App functionality (the nickname) |
| Email address | Personal info | Required | Account management |
| User IDs | Personal info | Required | App functionality, Account management |
| Other actions | App activity | Required | App functionality (rolls, stats, achievements) |
| Other user-generated content | App activity | Optional | App functionality (the message and picture in a bug report) |
| Crash logs | App info and performance | Optional | App functionality (the errors in a bug report) |
| Diagnostics | App info and performance | Optional | App functionality (the rest of a bug report) |

Don't tick any others.
