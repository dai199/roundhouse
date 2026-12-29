class AxSetup
  def self.run
    AxUser.delete_all
    AxUser.create!(id: 1, name: "Al", email: "a@x", password: "secret", auth_token: "tok")
    true
  end

  def self.bad = AxUser.new(name: "toolong", email: "nope", password: "x").tap(&:valid?)
end
