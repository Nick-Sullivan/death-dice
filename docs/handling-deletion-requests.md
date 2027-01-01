# Handling account deletion requests (maintainer notes)

Players do it themselves in the app (Account → Delete account). That files a request in the stats table. Every day at 1:00pm Adelaide time (12:00pm outside daylight saving), the `<prefix>-DeleteAccounts` Lambda works through the requests:

1. It deletes the login.
2. It removes their nickname and account ID from the history files. The dice stay, as if an anonymous player had thrown them.
3. It deletes their stats.

It repeats this for a week, because the last games take a few days to reach history, and then forgets the request. If it fails, you get the usual Lambda error email, and it tries again the next day.

## When someone emails instead

`docs/delete-account.md` promises it's done within 30 days.

1. Check the email came from the account's own address. If not, ask them to send it from there.
2. File the request for them. Without `--yes`, it only finds the account:

   ```
   mise run analytics:delete-account production <email>
   mise run analytics:delete-account production <email> --yes
   ```

3. Reply to say it will be gone within a day.

## Good to know

- To cancel a request before the job runs, delete its item from the stats table: `account_id` is `#delete` and `sk` is their account ID. Afterwards, the login and stats are gone for good.
- The history bucket keeps the old version of each file for 30 days, in case the job ever damages one.
- Athena results you've saved by hand are in the history bucket under `athena/`, and the job doesn't touch them. Delete any that have nicknames in them.
