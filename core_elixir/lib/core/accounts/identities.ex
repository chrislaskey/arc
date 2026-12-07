defmodule Core.Accounts.Identities do
  @moduledoc """
  Logging in with another service's account, Apple's, Google's or
  GitHub's, as `accounts::identities` in the Rust core does, see
  `docs/design/accounts-sign-in-providers.md`. Rust talks to the provider
  and sends what it proved; here it becomes an account. An identity is
  found by its provider and subject, never the email. An unknown one with
  a verified email is connected to the confirmed account that has it,
  which is mailed so; else it signs up, confirmed at once. The backend
  never sends mail: it answers what to send, and Rust sends it.
  """
  alias Core.Accounts
  alias Core.Accounts.Preferences
  alias Core.App.{Communities, Users}
  alias Core.Data.{AccountsCredentials, AccountsUsers, AccountsUsersIdentities, AppSyncVersions}
  alias Core.Helpers.{Ids, Time}
  alias Core.Repo

  @doc """
  Signs in with the identity, as `identities::sign_in` does: a session,
  or with `challenge`, a device's code. `trial_user_id` makes a trial the
  person's own when the identity finds no account.
  """
  def sign_in(params) do
    with {:ok, email} <- checked_email(params["email"]),
         :ok <- checked_provider(params["provider"]),
         {:ok, subject} <- checked_subject(params["subject"]) do
      Repo.transaction(fn ->
        AppSyncVersions.lock()
        {account, mail} = account_of(params, subject, email)
        account = Accounts.terms_accepted(account, params["terms_version"])

        finished =
          case params["challenge"] do
            challenge when is_binary(challenge) and challenge != "" -> Accounts.device_code_of(account, challenge)
            _ -> Accounts.session_of(account)
          end

        %{"finished" => finished, "mail" => mail}
      end)
    end
  end

  @doc "The user's identities, oldest first."
  def list(user_id) do
    case Ids.cast(user_id) do
      nil -> {:error, :not_found}
      _ -> {:ok, user_id |> AccountsUsersIdentities.list_of_user() |> Enum.map(&AccountsUsersIdentities.to_wire/1)}
    end
  end

  @doc """
  Connects the identity to the user's confirmed account, from the account
  page, as `identities::connect` does: refused when another account has
  it, answered as it is when this one does.
  """
  def connect(params) do
    with {:ok, email} <- checked_email(params["email"]),
         :ok <- checked_provider(params["provider"]),
         {:ok, subject} <- checked_subject(params["subject"]),
         {:ok, account} <- full_account(params["user_id"]) do
      case AccountsUsersIdentities.get_by_subject(params["provider"], subject) do
        %AccountsUsersIdentities{user_id: user_id} = known when user_id == account.id ->
          {:ok, %{"identity" => AccountsUsersIdentities.to_wire(known), "mail" => nil}}

        %AccountsUsersIdentities{} ->
          {:error, :identity_taken}

        nil ->
          Repo.transaction(fn ->
            identity =
              AccountsUsersIdentities.create(account.id, params["provider"], subject, email, params["refresh_token"])

            %{"identity" => AccountsUsersIdentities.to_wire(identity), "mail" => connected_mail(account, params)}
          end)
      end
    end
  end

  @doc """
  Disconnects one of the user's identities, as `identities::delete` does,
  answering it. With `sign_in_code_enabled` false, the account keeps a
  way in: a password or another identity.
  """
  def delete(user_id, id, sign_in_code_enabled) do
    with id when is_binary(id) <- Ids.cast(id) && id,
         %AccountsUsersIdentities{} = identity <- AccountsUsersIdentities.get(id),
         true <- identity.user_id == user_id do
      others = length(AccountsUsersIdentities.list_of_user(user_id)) - 1

      if sign_in_code_enabled != true and others == 0 and is_nil(AccountsCredentials.get(user_id)) do
        {:error, :identity_last_way_in}
      else
        AccountsUsersIdentities.delete(identity)
        {:ok, AccountsUsersIdentities.to_wire(identity)}
      end
    else
      _ -> {:error, :not_found}
    end
  end

  defp account_of(params, subject, email) do
    case AccountsUsersIdentities.get_by_subject(params["provider"], subject) do
      %AccountsUsersIdentities{} = known ->
        AccountsUsersIdentities.update_signed_in(known, params["refresh_token"])
        {AccountsUsers.get(known.user_id), nil}

      nil ->
        if params["email_verified"] != true, do: Repo.rollback(:provider_email_not_verified)

        case AccountsUsers.get_by_email(email) do
          %AccountsUsers{confirmed_at: %DateTime{}, trial_expires_at: nil} = account ->
            AccountsUsersIdentities.create(account.id, params["provider"], subject, email, params["refresh_token"])
            {account, connected_mail(account, params)}

          # A trial's address is made up, and nobody proves it
          %AccountsUsers{trial_expires_at: %DateTime{}} ->
            Repo.rollback(:exists)

          _ ->
            {signed_up(params, subject, email), nil}
        end
    end
  end

  defp signed_up(params, subject, email) do
    now = Time.now()
    name = params["name"]

    account =
      case {params["trial_user_id"], params["sign_up_enabled"]} do
        {trial_id, _} when is_binary(trial_id) ->
          trial = AccountsUsers.get(trial_id)
          if is_nil(trial) or is_nil(trial.trial_expires_at), do: Repo.rollback(:not_a_trial)
          Users.update_name_in(trial.id, name_given(name, email, trial.id))
          trial |> Accounts.trial_signed_up(email, now) |> AccountsUsers.update()

        {_, true} ->
          case AccountsUsers.get_by_email(email) do
            %AccountsUsers{} = unconfirmed -> AccountsUsers.delete_unconfirmed(unconfirmed)
            nil -> :ok
          end

          account =
            AccountsUsers.create(%AccountsUsers{
              id: Ids.new(),
              email: email,
              confirmed_at: now,
              inserted_at: now,
              updated_at: now
            })

          Users.create_in(account.id, name_given(name, email, account.id))
          Communities.create_in(account.id, Communities.personal_name())
          account

        _ ->
          Repo.rollback(:sign_ups_closed)
      end

    AccountsUsersIdentities.create(account.id, params["provider"], subject, email, params["refresh_token"])
    account
  end

  # The provider's name, numbered when taken; the email's when it gave none
  defp name_given(name, email, id) do
    case is_binary(name) && String.trim(name) do
      trimmed when is_binary(trimmed) and trimmed != "" -> Users.name_numbered_in(trimmed, id)
      _ -> Users.name_from_email_in(email, id)
    end
  end

  defp connected_mail(account, params) do
    %{
      "kind" => "identity_connected",
      "to" => account.email,
      "locale" => Preferences.mail_locale(account.id, params["locale"] || "en"),
      "code" => nil,
      "provider" => params["provider"]
    }
  end

  defp full_account(user_id) do
    case Ids.cast(user_id) && AccountsUsers.get(user_id) do
      %AccountsUsers{deleted_at: nil, confirmed_at: %DateTime{}, trial_expires_at: nil} = account -> {:ok, account}
      %AccountsUsers{deleted_at: nil} -> {:error, :identity_needs_account}
      _ -> {:error, :not_found}
    end
  end

  defp checked_email(email) do
    case AccountsUsers.checked_email(email) do
      nil -> {:error, {:invalid, %{"email" => ["is not an email address"]}}}
      email -> {:ok, email}
    end
  end

  defp checked_provider(provider) do
    if AccountsUsersIdentities.provider?(provider),
      do: :ok,
      else: {:error, {:invalid, %{"provider" => ["is not a sign-in provider"]}}}
  end

  defp checked_subject(subject) when is_binary(subject) and subject != "" and byte_size(subject) <= 255,
    do: {:ok, subject}

  defp checked_subject(_subject), do: {:error, {:invalid, %{"subject" => ["is not a provider's id"]}}}
end
