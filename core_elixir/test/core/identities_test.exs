defmodule Core.IdentitiesTest do
  use Core.BackendCase, async: false

  alias Core.Accounts
  alias Core.Accounts.{Identities, TrialUsers}
  alias Core.App.Users

  @terms "2026-11-22"

  defp google(subject, email, extra \\ %{}) do
    Map.merge(
      %{
        "provider" => "google",
        "subject" => subject,
        "email" => email,
        "email_verified" => true,
        "name" => "Alice Smith",
        "refresh_token" => nil,
        "sign_up_enabled" => true,
        "trial_user_id" => nil,
        "challenge" => nil,
        "terms_version" => @terms,
        "locale" => "en"
      },
      extra
    )
  end

  test "a new identity signs up, confirmed, and signs in again by its subject" do
    {:ok, %{"finished" => session, "mail" => nil}} = Identities.sign_in(google("g-1", " Alice@Example.com "))
    assert session["email"] == "alice@example.com"
    assert session["user"]["name"] == "Alice Smith"
    assert {:ok, %{"user" => %{"id" => id}}} = Users.get_by_token(session["token"])
    assert {:ok, %{"confirmed_at" => confirmed}} = Accounts.users_get(id)
    assert confirmed

    {:ok, %{"finished" => again}} =
      Identities.sign_in(google("g-1", "alice@elsewhere.com", %{"sign_up_enabled" => false}))

    assert again["user"]["id"] == id
    assert again["email"] == "alice@example.com"
    assert {:ok, [%{"provider" => "google", "email" => "alice@example.com"}]} = Identities.list(id)

    {:ok, %{"finished" => numbered}} = Identities.sign_in(google("g-2", "bob@example.com"))
    assert numbered["user"]["name"] == "Alice Smith1"
  end

  test "an unverified email and closed sign-ups are refused" do
    assert Identities.sign_in(google("g-1", "a@example.com", %{"email_verified" => false})) ==
             {:error, :provider_email_not_verified}

    assert Identities.sign_in(google("g-1", "a@example.com", %{"sign_up_enabled" => false})) ==
             {:error, :sign_ups_closed}

    assert {:error, {:invalid, _}} = Identities.sign_in(google("g-1", "a@example.com", %{"provider" => "myspace"}))
  end

  test "an identity with a confirmed account's email connects to it and mails it, or a device gets its code" do
    alice = signed_up("alice@example.com")["user"]["id"]

    {:ok, %{"finished" => %{"code" => code}, "mail" => mail}} =
      Identities.sign_in(google("g-1", "alice@example.com", %{"challenge" => "a challenge"}))

    assert %{"kind" => "identity_connected", "to" => "alice@example.com", "provider" => "google"} = mail
    assert {:ok, %{"user" => %{"id" => ^alice}}} = Accounts.sign_in_with_device_code(code, "a challenge")
  end

  test "from a trial, the trial becomes the account" do
    {:ok, guest} = TrialUsers.create(10)
    trial = guest["user"]["id"]

    {:ok, %{"finished" => session}} =
      Identities.sign_in(google("g-1", "bob@example.com", %{"trial_user_id" => trial}))

    assert session["user"]["id"] == trial
    assert {:ok, %{"email" => "bob@example.com", "trial_expires_at" => nil}} = Accounts.users_get(trial)
  end

  test "connect and delete from the account page" do
    alice = signed_up("alice@example.com")["user"]["id"]
    bob = signed_up("bob@example.com")["user"]["id"]
    github = %{"provider" => "github", "subject" => "gh-1", "email" => "alice@work.example.com", "locale" => "en"}

    {:ok, %{"identity" => identity, "mail" => %{"kind" => "identity_connected"}}} =
      Identities.connect(Map.put(github, "user_id", alice))

    assert {:ok, %{"identity" => ^identity, "mail" => nil}} = Identities.connect(Map.put(github, "user_id", alice))
    assert Identities.connect(Map.put(github, "user_id", bob)) == {:error, :identity_taken}
    assert Identities.delete(bob, identity["id"], true) == {:error, :not_found}
    assert Identities.delete(alice, identity["id"], false) == {:error, :identity_last_way_in}
    assert {:ok, %{"id" => id}} = Identities.delete(alice, identity["id"], true)
    assert id == identity["id"]
    assert Identities.list(alice) == {:ok, []}
  end
end
