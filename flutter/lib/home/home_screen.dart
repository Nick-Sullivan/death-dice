import "dart:math";
import 'package:death_dice/app/services_scope.dart';
import 'package:death_dice/game/game_connection.dart';
import 'package:death_dice/game/game_state.dart';
import 'package:death_dice/storage/keys.dart';
import 'package:death_dice/storage/local_store.dart';
import 'package:death_dice/account/account_screen.dart';
import 'package:death_dice/account/cognito_client.dart';
import 'package:death_dice/game/game_screen.dart';
import 'package:death_dice/account/log_in_screen.dart';
import 'package:death_dice/game/rule_screen.dart';
import 'package:flutter/material.dart';

import 'package:death_dice/account/account.dart';

class HomeScreen extends StatefulWidget {
  const HomeScreen({super.key});

  @override
  State<HomeScreen> createState() => _HomeScreenState();
}

class _HomeScreenState extends State<HomeScreen> {
  late final LocalStore database = ServicesScope.of(context).store;
  late final GameConnection websocket = ServicesScope.of(context).game;
  late final CognitoClient cognito = ServicesScope.of(context).cognito;
  final AssetImage background = const AssetImage(
    "assets/images/can-in-forest.jpg",
  );
  final AssetImage canLogo = const AssetImage("assets/images/can-logo.png");
  late final TextEditingController nameController;
  late final TextEditingController gameCodeController;
  late final String username;
  late final Account account;
  bool isLoading = true;
  String playerId = "default";

  @override
  void dispose() {
    nameController.dispose();
    gameCodeController.dispose();
    super.dispose();
  }

  @override
  void initState() {
    nameController = TextEditingController(text: createRandomName());
    gameCodeController = TextEditingController();
    Future.value()
        .then((_) => initVariablesFromDatabase())
        .then((_) => connect())
        .then((_) => isLoading = false)
        .then((_) => setState(() {}));
    super.initState();
  }

  void initVariablesFromDatabase() {
    var accountId = database.read(accountIdKey);
    var accountEmail = database.read(accountEmailKey);
    account = Account(accountId, accountEmail);
    username = database.read(usernameKey);
    if (database.containsKey(playerIdKey)) {
      playerId = database.read(playerIdKey);
    }
  }

  @override
  Widget build(BuildContext context) {
    return Scaffold(
      resizeToAvoidBottomInset: false,
      appBar: buildAppBar(),
      body: Container(
        constraints: const BoxConstraints.expand(),
        decoration: BoxDecoration(
          image: DecorationImage(
            alignment: Alignment.bottomCenter,
            colorFilter: ColorFilter.mode(
              Colors.black.withValues(alpha: 0.5),
              BlendMode.dstATop,
            ),
            fit: BoxFit.cover,
            image: background,
          ),
        ),
        child: SingleChildScrollView(
          child: Column(
            children: <Widget>[
              // Padding(
              //   padding: const EdgeInsets.only(top: 30.0, bottom: 30.0),
              //   child: buildLogo(),
              // ),
              Padding(
                padding: const EdgeInsets.only(
                  top: 30,
                  left: 15,
                  right: 15,
                  bottom: 30,
                ),
                child: buildName(),
              ),
              Padding(
                padding: const EdgeInsets.only(bottom: 30),
                child: buildNewGame(),
              ),
              Padding(
                padding: const EdgeInsets.only(left: 15, right: 15),
                child: buildJoinGame(),
              ),
            ],
          ),
        ),
      ),
    );
  }

  AppBar buildAppBar() {
    return AppBar(
      title: const Text('Death Dice'),
      backgroundColor: Theme.of(context).primaryColor,
      actions: [
        PopupMenuButton(
          itemBuilder: (_) {
            var popMenus = [
              const PopupMenuItem(value: 0, child: Text("Account")),
              const PopupMenuItem(value: 1, child: Text("Rules")),
              const PopupMenuItem(value: 2, child: Text("Log out")),
            ];
            return popMenus;
          },
          onSelected: ((value) {
            if (value == 0) {
              Navigator.push(
                context,
                MaterialPageRoute(
                  builder: (context) =>
                      AccountScreen(accountId: account.id, username: username),
                ),
              );
            }
            if (value == 1) {
              Navigator.push(
                context,
                MaterialPageRoute(builder: (context) => RuleScreen()),
              );
            }
            if (value == 2) {
              // Log out: drop the connection too, or the next login opens a
              // second one while this one keeps reconnecting.
              websocket.close();
              cognito.signOut();
              database.delete(usernameKey);
              database.delete(passwordKey);
              database.delete(accountIdKey);
              Navigator.pushReplacement(
                context,
                MaterialPageRoute(builder: (context) => const LogInScreen()),
              );
            }
          }),
        ),
      ],
    );
  }

  Widget buildLogo() {
    var image = isLoading
        ? CircularProgressIndicator(color: Theme.of(context).primaryColor)
        : Image(image: canLogo);
    return Center(child: SizedBox(width: 150, height: 100, child: image));
  }

  Widget buildName() {
    return TextField(
      controller: nameController,
      decoration: const InputDecoration(
        labelStyle: TextStyle(color: Colors.black),
        labelText: 'Name',
        fillColor: Color(0xaabebfc3),
        filled: true,
      ),
      enabled: !isLoading,
    );
  }

  Widget buildNewGame() {
    return Container(
      height: 50,
      width: 250,
      decoration: BoxDecoration(
        color: isLoading ? Colors.grey : Theme.of(context).primaryColor,
        borderRadius: BorderRadius.circular(20),
      ),
      child: TextButton(
        onPressed: isLoading
            ? null
            : () async {
                setState(() => isLoading = true);
                createGame();
              },
        child: const Text(
          'New Game',
          style: TextStyle(color: Colors.white, fontSize: 25),
        ),
      ),
    );
  }

  Widget buildJoinGame() {
    return Row(
      mainAxisAlignment: MainAxisAlignment.center,
      children: [
        Expanded(
          flex: 1,
          child: TextField(
            controller: gameCodeController,
            decoration: const InputDecoration(
              border: OutlineInputBorder(),
              labelStyle: TextStyle(color: Colors.black),
              labelText: 'Game code',
              fillColor: Color(0xaabebfc3),
              filled: true,
            ),
            enabled: !isLoading,
          ),
        ),
        Expanded(
          flex: 1,
          child: Container(
            height: 50,
            width: 250,
            decoration: BoxDecoration(
              color: isLoading ? Colors.grey : Theme.of(context).primaryColor,
              borderRadius: BorderRadius.circular(20),
            ),
            child: TextButton(
              onPressed: isLoading
                  ? null
                  : () async {
                      setState(() => isLoading = true);
                      joinGame();
                    },
              child: const Text(
                'Join',
                style: TextStyle(color: Colors.white, fontSize: 25),
              ),
            ),
          ),
        ),
      ],
    );
  }

  void connect() async {
    websocket.connect(onError);
    websocket.listenToGameState(onGameState);
    var success = await websocket.setSession(playerId);
    if (success) {
      playerId = websocket.cache.sessionId!;
      return;
    }

    await websocket.getSession();
    playerId = websocket.cache.sessionId!;
    await database.write(playerIdKey, playerId);
  }

  void createGame() async {
    await createPlayer();
    await websocket.createGame();
  }

  void joinGame() async {
    await createPlayer();
    await websocket.joinGame(gameCodeController.text);
  }

  /// Without a token (say the refresh failed offline) the game still works,
  /// but this player's rounds don't count towards their stats.
  Future<void> createPlayer() async {
    String? idToken;
    try {
      idToken = await cognito.getIdToken(username);
    } catch (e) {
      debugPrint("No ID token, playing anonymously: $e");
    }
    await websocket.createPlayer(nameController.text, account.id, idToken);
  }

  void onGameState(GameState gamestate) {
    if (!mounted) return;
    Navigator.pushReplacement(
      context,
      MaterialPageRoute(builder: (context) => const GameScreen()),
    );
  }

  void onError(String error) {
    debugPrint(error);
    // The connection keeps this callback after we've moved to the game screen.
    if (!mounted) return;
    ScaffoldMessenger.of(context).showSnackBar(SnackBar(content: Text(error)));
    // websocket.close();
    setState(() => isLoading = false);
  }

  String createRandomName() {
    const list = [
      'A Big Carrot 🥕',
      'A Grapist 🍇',
      'aii yaaa',
      'Big Boi 🍆',
      'Biggus Dickus',
      'bongz4lyfe',
      'Brett Maher',
      'Deez Nuts',
      'Definitely not Roib',
      'Dice Lover',
      'Dirk Cuckold',
      'Dong Swanson',
      'Dr Roib',
      'Eggies 🥚🥚🥚',
      'Girthy Baby 👶',
      'Hanz Shuttlecock',
      'Im so thirsty',
      'Jam Fucker',
      'Lets fuck this pig',
      'Like an Ogre 🧅',
      'Magician',
      'Mike Rotch',
      'Moist Panda',
      'Mr Illeven 🤢',
      'Mr Twelve',
      'Poop 💩',
      'Ready for a drink 🍺',
      'Rimmed by a redneck',
      'Roib',
      'Schubert the Cat',
      'Shower Lover',
      'Sodomy Wizard',
      'Spread by an inbred',
      'Thicc',
      'Uncomfortable Horse',
      'Wet Boy',
      'Wing Lover 🐔',
      'Wish Purchaser',
      'you up?',
    ];

    return list[Random().nextInt(list.length)];
  }
}
