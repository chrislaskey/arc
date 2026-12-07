defmodule Core.Data.AccountsUsersIdentities do
  @moduledoc """
  Identity records: the `accounts_users_identities` schema and its reads
  and writes, the accounts of other services a person logs in with, found
  by the provider and its id for the person, `subject`. Never synced.
  """
  use Ecto.Schema
  import Ecto.Query
  alias Core.Helpers.{Ids, Time}
  alias Core.Repo

  @providers ~w(apple google github)

  @primary_key {:id, Ecto.UUID, autogenerate: false}
  schema "accounts_users_identities" do
    field :user_id, Ecto.UUID
    field :provider, :string
    field :subject, :string
    field :email, :string
    field :refresh_token, :string
    field :inserted_at, :utc_datetime_usec
    field :updated_at, :utc_datetime_usec
    field :last_signed_in_at, :utc_datetime_usec
  end

  @doc "Whether the provider is one an identity may be of."
  def provider?(provider), do: provider in @providers

  @doc "The identity as Rust's `Identity` is written, never its refresh token."
  def to_wire(identity) do
    %{
      "id" => identity.id,
      "user_id" => identity.user_id,
      "provider" => identity.provider,
      "subject" => identity.subject,
      "email" => identity.email,
      "inserted_at" => Time.to_wire(identity.inserted_at),
      "updated_at" => Time.to_wire(identity.updated_at),
      "last_signed_in_at" => Time.to_wire(identity.last_signed_in_at)
    }
  end

  @doc "A new identity of the user, signed in with now."
  def create(user_id, provider, subject, email, refresh_token) do
    now = Time.now()

    Repo.insert!(%__MODULE__{
      id: Ids.new(),
      user_id: user_id,
      provider: provider,
      subject: subject,
      email: email,
      refresh_token: refresh_token,
      inserted_at: now,
      updated_at: now,
      last_signed_in_at: now
    })
  end

  def get(id), do: Repo.get(__MODULE__, id)

  @doc "The identity of the provider's account, or nil."
  def get_by_subject(provider, subject),
    do: Repo.one(from i in __MODULE__, where: i.provider == ^provider and i.subject == ^subject)

  @doc "The user's identities, oldest first."
  def list_of_user(user_id),
    do: Repo.all(from i in __MODULE__, where: i.user_id == ^user_id, order_by: [i.inserted_at, i.id])

  @doc "Records a sign-in with it now, and the refresh token it gave, when it gave one."
  def update_signed_in(identity, refresh_token) do
    now = Time.now()

    identity
    |> Ecto.Changeset.change(
      last_signed_in_at: now,
      updated_at: now,
      refresh_token: refresh_token || identity.refresh_token
    )
    |> Repo.update!()
  end

  def delete(identity), do: Repo.delete!(identity)

  @doc "Forgets every identity of the user, as their account is deleted."
  def delete_of_user(user_id), do: Repo.delete_all(from i in __MODULE__, where: i.user_id == ^user_id)
end
